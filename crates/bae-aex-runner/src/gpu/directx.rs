//! DirectX 12 for plug-ins that render with it: on graphics cards that are not NVIDIA's, and
//! for plug-ins that do not take CUDA. A world is a buffer shaders may write
//! (`ID3D12Resource`); the plug-in puts its work into the queue it is told of.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_11_0;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_UNKNOWN, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_CREATE_FACTORY_FLAGS,
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIFactory6,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::Interface as _;

/// The fastest graphics card, a queue plug-ins put work into, and the buffers handed out.
pub(super) struct DirectX {
    device: ID3D12Device,
    queue: ID3D12CommandQueue,
    buffers: Mutex<Vec<(ID3D12Resource, usize)>>,
    copies: Mutex<Copies>,
}

/// What copies between the buffers and memory.
struct Copies {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    fence: ID3D12Fence,
    done: HANDLE,
    value: u64,
    /// Memory the card reads and memory it writes, as large as was needed so far.
    up: Option<(ID3D12Resource, usize)>,
    down: Option<(ID3D12Resource, usize)>,
}

// SAFETY: D3D12's devices, queues and resources may be used from any thread; the list and its
// allocator are used by who holds the lock.
unsafe impl Send for DirectX {}
// SAFETY: as above.
unsafe impl Sync for DirectX {}

fn said(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {e}")
}

impl DirectX {
    /// `software`: Windows' own card made of the processor (for tests).
    pub(super) fn open(software: bool) -> Result<DirectX, String> {
        // SAFETY: calls of the system's libraries with values of our own.
        unsafe {
            let factory: IDXGIFactory6 =
                CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)).map_err(said("DXGI"))?;
            let adapter: IDXGIAdapter1 = if software {
                factory.EnumWarpAdapter().map_err(said("WARP"))?
            } else {
                (0..)
                    .map_while(|i| {
                        factory
                            .EnumAdapterByGpuPreference::<IDXGIAdapter1>(
                                i,
                                DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE,
                            )
                            .ok()
                    })
                    .find(|a| {
                        let is = a.GetDesc1().map(|d| d.Flags).unwrap_or(0);
                        is & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0
                    })
                    .ok_or("no graphics card for DirectX 12")?
            };
            let mut device: Option<ID3D12Device> = None;
            D3D12CreateDevice(&adapter, D3D_FEATURE_LEVEL_11_0, &mut device)
                .map_err(said("a DirectX 12 device"))?;
            let device = device.ok_or("no DirectX 12 device")?;
            let kind = D3D12_COMMAND_LIST_TYPE_DIRECT;
            let queue: ID3D12CommandQueue = device
                .CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
                    Type: kind,
                    ..Default::default()
                })
                .map_err(said("a command queue"))?;
            let allocator: ID3D12CommandAllocator = device
                .CreateCommandAllocator(kind)
                .map_err(said("a command allocator"))?;
            let list: ID3D12GraphicsCommandList = device
                .CreateCommandList(0, kind, &allocator, None)
                .map_err(said("a command list"))?;
            list.Close().map_err(said("a command list"))?;
            let fence = device
                .CreateFence(0, D3D12_FENCE_FLAG_NONE)
                .map_err(said("a fence"))?;
            let done = CreateEventW(None, false, false, None).map_err(said("an event"))?;
            Ok(DirectX {
                device,
                queue,
                buffers: Mutex::new(Vec::new()),
                copies: Mutex::new(Copies {
                    allocator,
                    list,
                    fence,
                    done,
                    value: 0,
                    up: None,
                    down: None,
                }),
            })
        }
    }

    pub(super) fn device_ptr(&self) -> *mut c_void {
        self.device.as_raw()
    }

    pub(super) fn queue_ptr(&self) -> *mut c_void {
        self.queue.as_raw()
    }

    fn buffer(&self, bytes: usize, heap: D3D12_HEAP_TYPE) -> Result<ID3D12Resource, String> {
        let (flags, state) = match heap {
            D3D12_HEAP_TYPE_UPLOAD => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_GENERIC_READ),
            D3D12_HEAP_TYPE_READBACK => (D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST),
            _ => (
                D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS,
                D3D12_RESOURCE_STATE_COMMON,
            ),
        };
        let mut made: Option<ID3D12Resource> = None;
        // SAFETY: descriptions of our own, and an out value.
        unsafe {
            self.device
                .CreateCommittedResource(
                    &D3D12_HEAP_PROPERTIES {
                        Type: heap,
                        ..Default::default()
                    },
                    D3D12_HEAP_FLAG_NONE,
                    &D3D12_RESOURCE_DESC {
                        Dimension: D3D12_RESOURCE_DIMENSION_BUFFER,
                        Width: bytes.max(1) as u64,
                        Height: 1,
                        DepthOrArraySize: 1,
                        MipLevels: 1,
                        Format: DXGI_FORMAT_UNKNOWN,
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        Layout: D3D12_TEXTURE_LAYOUT_ROW_MAJOR,
                        Flags: flags,
                        ..Default::default()
                    },
                    state,
                    None,
                    &mut made,
                )
                .map_err(|e| format!("a buffer of {bytes} bytes: {e}"))?;
        }
        made.ok_or_else(|| format!("no buffer of {bytes} bytes"))
    }

    pub(super) fn alloc(&self, bytes: usize) -> Result<*mut c_void, String> {
        let buffer = self.buffer(bytes, D3D12_HEAP_TYPE_DEFAULT)?;
        let p = buffer.as_raw();
        self.buffers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((buffer, bytes));
        Ok(p)
    }

    pub(super) fn free(&self, memory: *mut c_void) {
        self.buffers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(b, _)| b.as_raw() != memory);
    }

    /// The buffer at `memory`, if it holds `bytes`.
    fn known(&self, memory: *mut c_void, bytes: usize) -> Result<ID3D12Resource, String> {
        let buffers = self.buffers.lock().unwrap_or_else(|e| e.into_inner());
        let (buffer, size) = buffers
            .iter()
            .find(|(b, _)| b.as_raw() == memory)
            .ok_or("not a buffer of this device")?;
        if bytes > *size {
            return Err("more bytes than the buffer holds".into());
        }
        Ok(buffer.clone())
    }

    pub(super) fn write(&self, memory: *mut c_void, bytes: &[u8]) -> Result<(), String> {
        let to = self.known(memory, bytes.len())?;
        let mut copies = self.copies.lock().unwrap_or_else(|e| e.into_inner());
        let from = self.room(&mut copies.up, bytes.len(), D3D12_HEAP_TYPE_UPLOAD)?;
        let mut at = std::ptr::null_mut();
        // SAFETY: the buffer is mapped while it is written, and holds as many bytes.
        unsafe {
            let nothing = D3D12_RANGE { Begin: 0, End: 0 };
            from.Map(0, Some(&nothing), Some(&mut at))
                .map_err(said("a buffer's memory"))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), at.cast(), bytes.len());
            from.Unmap(0, None);
        }
        self.copy(&mut copies, &to, &from, bytes.len())
    }

    pub(super) fn read(&self, memory: *mut c_void, bytes: &mut [u8]) -> Result<(), String> {
        let from = self.known(memory, bytes.len())?;
        let mut copies = self.copies.lock().unwrap_or_else(|e| e.into_inner());
        let to = self.room(&mut copies.down, bytes.len(), D3D12_HEAP_TYPE_READBACK)?;
        self.copy(&mut copies, &to, &from, bytes.len())?;
        let mut at = std::ptr::null_mut();
        // SAFETY: as in `write`.
        unsafe {
            let all = D3D12_RANGE {
                Begin: 0,
                End: bytes.len(),
            };
            to.Map(0, Some(&all), Some(&mut at))
                .map_err(said("a buffer's memory"))?;
            std::ptr::copy_nonoverlapping(at.cast(), bytes.as_mut_ptr(), bytes.len());
            to.Unmap(0, Some(&D3D12_RANGE { Begin: 0, End: 0 }));
        }
        Ok(())
    }

    /// The buffer in `slot`, a larger one if it is too small.
    fn room(
        &self,
        slot: &mut Option<(ID3D12Resource, usize)>,
        bytes: usize,
        heap: D3D12_HEAP_TYPE,
    ) -> Result<ID3D12Resource, String> {
        if let Some((buffer, size)) = slot
            && *size >= bytes
        {
            return Ok(buffer.clone());
        }
        let buffer = self.buffer(bytes, heap)?;
        *slot = Some((buffer.clone(), bytes));
        Ok(buffer)
    }

    /// After the work queued before; comes back when it is done.
    fn copy(
        &self,
        copies: &mut Copies,
        to: &ID3D12Resource,
        from: &ID3D12Resource,
        bytes: usize,
    ) -> Result<(), String> {
        if bytes == 0 {
            return Ok(());
        }
        // SAFETY: the list is ours, and its last work is done (it was waited for).
        unsafe {
            copies.allocator.Reset().map_err(said("the allocator"))?;
            copies
                .list
                .Reset(&copies.allocator, None)
                .map_err(said("the list"))?;
            copies.list.CopyBufferRegion(to, 0, from, 0, bytes as u64);
            copies.list.Close().map_err(said("the list"))?;
            let list = copies.list.cast().map_err(said("the list"))?;
            self.queue.ExecuteCommandLists(&[Some(list)]);
            copies.value += 1;
            self.queue
                .Signal(&copies.fence, copies.value)
                .map_err(said("the queue"))?;
            if copies.fence.GetCompletedValue() < copies.value {
                copies
                    .fence
                    .SetEventOnCompletion(copies.value, copies.done)
                    .map_err(said("the fence"))?;
                WaitForSingleObject(copies.done, INFINITE);
            }
            // (The card is gone: every value is reached then.)
            self.device
                .GetDeviceRemovedReason()
                .map_err(said("the graphics card"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a plug-in does with what it is given: work of its own in the queue, between a world
    /// it reads and one it writes.
    #[test]
    fn worlds_go_to_the_card_and_come_back() {
        let card = DirectX::open(true).unwrap();
        let bytes: Vec<u8> = (0..64 * 1024).map(|i| (i * 7 % 251) as u8).collect();
        let (one, two) = (
            card.alloc(bytes.len()).unwrap(),
            card.alloc(80_000).unwrap(),
        );
        card.write(one, &bytes).unwrap();
        // SAFETY: the pointers a plug-in gets are these objects.
        unsafe {
            let device = card.device_ptr();
            let device = ID3D12Device::from_raw_borrowed(&device).unwrap();
            let queue = card.queue_ptr();
            let queue = ID3D12CommandQueue::from_raw_borrowed(&queue).unwrap();
            let from = ID3D12Resource::from_raw_borrowed(&one).unwrap();
            let to = ID3D12Resource::from_raw_borrowed(&two).unwrap();
            assert_eq!(from.GetDesc().Width, bytes.len() as u64);
            let writes = to.GetDesc().Flags & D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
            assert!(writes.0 != 0);
            let kind = queue.GetDesc().Type;
            let allocator: ID3D12CommandAllocator = device.CreateCommandAllocator(kind).unwrap();
            let list: ID3D12GraphicsCommandList =
                device.CreateCommandList(0, kind, &allocator, None).unwrap();
            list.CopyBufferRegion(to, 0, from, 256, 1024);
            list.Close().unwrap();
            queue.ExecuteCommandLists(&[Some(list.cast().unwrap())]);
            // (`read` waits for it.)
            let mut back = vec![0; 1024];
            card.read(two, &mut back).unwrap();
            assert_eq!(back, bytes[256..1280]);
        }
        assert!(card.write(two, &vec![0; 80_001]).is_err());
        card.free(one);
        assert!(card.read(one, &mut [0; 4]).is_err());
    }
}
