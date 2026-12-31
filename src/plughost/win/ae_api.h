// The After Effects plug-in interface as seen by a Windows x64 plug-in: constants, structures and suite tables.
//
// Written from interface facts, not from Adobe's SDK: names, signatures and values come from the `after-effects-sys`
// bindings (Apache-2.0 / BSD-3-Clause / MIT / Zlib, see THIRD_PARTY.md), sizes and offsets are checked in
// ae_layout.cpp against the layout measured for plug-in API 13.28. The order of members is the interface; do not sort.
#pragma once
#include <cstddef>
#include <cstdint>

// --- Constants ---

enum : int32_t {
  PF_MAX_EFFECT_NAME_LEN = 31, PF_MAX_EFFECT_CATEGORY_NAME_LEN = 31, PF_MAX_EFFECT_PARAM_NAME_LEN = 31,
    PF_MAX_PARAM_DESCRIPTION_LEN = 31, PF_MAX_PARAM_VALUE_LEN = 31, PF_MAX_EFFECT_MSG_LEN = 255,
    PF_MAX_WORLD_WIDTH = 30000, PF_MAX_WORLD_HEIGHT = 30000, PF_MAX_CHAN8 = 255, PF_MAX_CHAN16 = 32768,
    PF_MAX_TIME_LEN = 31, PF_MAX_PATH_NAME_LEN = 31, PF_MAX_CURSOR_PLUS_ONE = 123
};
enum : int32_t {
  PF_HALF_CHAN8 = 128, PF_HALF_CHAN16 = 16384
};
enum : int32_t {
  PF_KernelFlag_2D = 0, PF_KernelFlag_1D = 1, PF_KernelFlag_UNNORMALIZED = 0, PF_KernelFlag_NORMALIZED = 2,
    PF_KernelFlag_CLAMP = 0, PF_KernelFlag_NO_CLAMP = 4, PF_KernelFlag_USE_LONG = 0, PF_KernelFlag_USE_CHAR = 8,
    PF_KernelFlag_USE_FIXED = 16, PF_KernelFlag_USE_UNDEFINED = 24, PF_KernelFlag_HORIZONTAL = 0,
    PF_KernelFlag_VERTICAL = 32, PF_KernelFlag_TRANSPARENT_BORDERS = 0, PF_KernelFlag_REPLICATE_BORDERS = 64,
    PF_KernelFlag_STRAIGHT_CONVOLVE = 0, PF_KernelFlag_ALPHA_WEIGHT_CONVOLVE = 128
};
enum : int32_t {
  PF_ParamIndex_NONE = -1, PF_ParamIndex_CHECK_ALL = -2, PF_ParamIndex_CHECK_ALL_EXCEPT_LAYER_PARAMS = -3,
    PF_ParamIndex_CHECK_ALL_HONOR_EXCLUDE = -4
};
enum : int32_t {
  AEGP_MAX_PATH_SIZE = 260, AEGP_MAX_ABOUT_STRING_SIZE = 256, AEGP_MAX_RQITEM_COMMENT_SIZE = 256,
    AEGP_MAX_TYPE_NAME_SIZE = 32, AEGP_MAX_ITEM_NAME_SIZE = 32, AEGP_MAX_LAYER_NAME_SIZE = 32,
    AEGP_MAX_MASK_NAME_SIZE = 32, AEGP_MAX_EFFECT_NAME_SIZE = 48, AEGP_MAX_EFFECT_MATCH_NAME_SIZE = 48,
    AEGP_MAX_EFFECT_CATEGORY_NAME_SIZE = 32, AEGP_MAX_STREAM_NAME_SIZE = 32, AEGP_MAX_STREAM_UNITS_SIZE = 32,
    AEGP_MAX_PROJ_NAME_SIZE = 48, AEGP_MAX_PLUGIN_NAME_SIZE = 32, AEGP_MAX_MARKER_NAME_SIZE = 64,
    AEGP_MAX_MARKER_URL_SIZE = 1024, AEGP_MAX_MARKER_TARGET_SIZE = 128, AEGP_MAX_MARKER_CHAPTER_SIZE = 128,
    AEGP_MAX_STREAM_MATCH_NAME_SIZE = 40
};
enum : int32_t {
  A_Err_NONE = 0, A_Err_GENERIC = 1, A_Err_STRUCT = 2, A_Err_PARAMETER = 3, A_Err_ALLOC = 4, A_Err_WRONG_THREAD = 5,
    A_Err_CONST_PROJECT_MODIFICATION = 6, A_Err_RESERVED_7 = 7, A_Err_RESERVED_8 = 8, A_Err_RESERVED_9 = 9,
    A_Err_RESERVED_10 = 10, A_Err_RESERVED_11 = 11, A_Err_RESERVED_12 = 12, A_Err_MISSING_SUITE = 13,
    A_Err_RESERVED_14 = 14, A_Err_RESERVED_15 = 15, A_Err_RESERVED_16 = 16, A_Err_RESERVED_17 = 17,
    A_Err_RESERVED_18 = 18, A_Err_RESERVED_19 = 19, A_Err_RESERVED_20 = 20, A_Err_RESERVED_21 = 21,
    A_Err_NOT_IN_CACHE_OR_COMPUTE_PENDING = 22, A_Err_PROJECT_LOAD_FATAL = 23, A_Err_EFFECT_APPLY_FATAL = 24,
    A_Err_LAST = 25
};
enum : int32_t {
  PF_Quality_DRAWING_AUDIO = -1, PF_Quality_LO = 0, PF_Quality_HI = 1
};
enum : int32_t {
  PF_MF_Alpha_PREMUL = 0, PF_MF_Alpha_STRAIGHT = 1
};
enum : int32_t {
  PF_Field_FRAME = 0, PF_Field_UPPER = 1, PF_Field_LOWER = 2
};
enum : int32_t {
  PF_Param_RESERVED = -1, PF_Param_LAYER = 0, PF_Param_SLIDER = 1, PF_Param_FIX_SLIDER = 2, PF_Param_ANGLE = 3,
    PF_Param_CHECKBOX = 4, PF_Param_COLOR = 5, PF_Param_POINT = 6, PF_Param_POPUP = 7, PF_Param_CUSTOM = 8,
    PF_Param_NO_DATA = 9, PF_Param_FLOAT_SLIDER = 10, PF_Param_ARBITRARY_DATA = 11, PF_Param_PATH = 12,
    PF_Param_GROUP_START = 13, PF_Param_GROUP_END = 14, PF_Param_BUTTON = 15, PF_Param_RESERVED2 = 16,
    PF_Param_RESERVED3 = 17, PF_Param_POINT_3D = 18
};
enum : int32_t {
  PF_Precision_INTEGER = 0, PF_Precision_TENTHS = 1, PF_Precision_HUNDREDTHS = 2, PF_Precision_THOUSANDTHS = 3,
    PF_Precision_TEN_THOUSANDTHS = 4
};
enum : int32_t {
  PF_ParamFlag_NONE = 0, PF_ParamFlag_RESERVED1 = 1, PF_ParamFlag_CANNOT_TIME_VARY = 2,
    PF_ParamFlag_CANNOT_INTERP = 4, PF_ParamFlag_RESERVED2 = 8, PF_ParamFlag_RESERVED3 = 16,
    PF_ParamFlag_COLLAPSE_TWIRLY = 32, PF_ParamFlag_SUPERVISE = 64, PF_ParamFlag_START_COLLAPSED = 32,
    PF_ParamFlag_USE_VALUE_FOR_OLD_PROJECTS = 128, PF_ParamFlag_LAYER_PARAM_IS_TRACKMATTE = 128,
    PF_ParamFlag_EXCLUDE_FROM_HAVE_INPUTS_CHANGED = 256, PF_ParamFlag_SKIP_REVEAL_WHEN_UNHIDDEN = 512,
    PF_ParamFlag_unused1 = 1024, PF_ParamFlag_RESERVED4 = 2048
};
enum : int32_t {
  PF_ParamFlags_ALL = -1
};
enum : int32_t {
  PF_Err_NONE = 0, PF_Err_OUT_OF_MEMORY = 4, PF_Err_INTERNAL_STRUCT_DAMAGED = 512, PF_Err_INVALID_INDEX = 513,
    PF_Err_UNRECOGNIZED_PARAM_TYPE = 514, PF_Err_INVALID_CALLBACK = 515, PF_Err_BAD_CALLBACK_PARAM = 516,
    PF_Err_CANNOT_PARSE_KEYFRAME_TEXT = 518
};
enum : int32_t {
  PF_WorldFlag_DEEP = 1, PF_WorldFlag_WRITEABLE = 2, PF_WorldFlag_RESERVED0 = 0x1000000,
    PF_WorldFlag_RESERVED1 = 0x2000000, PF_WorldFlag_RESERVED2 = 0x4000000, PF_WorldFlag_RESERVED3 = 0x8000000,
    PF_WorldFlag_RESERVED4 = 0x10000000, PF_WorldFlag_RESERVED5 = 0x20000000, PF_WorldFlag_RESERVED6 = 0x40000000,
    PF_WorldFlag_RESERVED = (-2147483647 - 1)
};
enum : int32_t {
  PF_OutFlag_NONE = 0, PF_OutFlag_KEEP_RESOURCE_OPEN = 1, PF_OutFlag_WIDE_TIME_INPUT = 2,
    PF_OutFlag_NON_PARAM_VARY = 4, PF_OutFlag_RESERVED6 = 8, PF_OutFlag_SEQUENCE_DATA_NEEDS_FLATTENING = 16,
    PF_OutFlag_I_DO_DIALOG = 32, PF_OutFlag_USE_OUTPUT_EXTENT = 64, PF_OutFlag_SEND_DO_DIALOG = 128,
    PF_OutFlag_DISPLAY_ERROR_MESSAGE = 256, PF_OutFlag_I_EXPAND_BUFFER = 512, PF_OutFlag_PIX_INDEPENDENT = 1024,
    PF_OutFlag_I_WRITE_INPUT_BUFFER = 2048, PF_OutFlag_I_SHRINK_BUFFER = 4096, PF_OutFlag_WORKS_IN_PLACE = 8192,
    PF_OutFlag_RESERVED8 = 16384, PF_OutFlag_CUSTOM_UI = 32768, PF_OutFlag_RESERVED7 = 0x10000,
    PF_OutFlag_REFRESH_UI = 0x20000, PF_OutFlag_NOP_RENDER = 0x40000, PF_OutFlag_I_USE_SHUTTER_ANGLE = 0x80000,
    PF_OutFlag_I_USE_AUDIO = 0x100000, PF_OutFlag_I_AM_OBSOLETE = 0x200000, PF_OutFlag_FORCE_RERENDER = 0x400000,
    PF_OutFlag_PiPL_OVERRIDES_OUTDATA_OUTFLAGS = 0x800000, PF_OutFlag_I_HAVE_EXTERNAL_DEPENDENCIES = 0x1000000,
    PF_OutFlag_DEEP_COLOR_AWARE = 0x2000000, PF_OutFlag_SEND_UPDATE_PARAMS_UI = 0x4000000,
    PF_OutFlag_AUDIO_FLOAT_ONLY = 0x8000000, PF_OutFlag_AUDIO_IIR = 0x10000000,
    PF_OutFlag_I_SYNTHESIZE_AUDIO = 0x20000000, PF_OutFlag_AUDIO_EFFECT_TOO = 0x40000000,
    PF_OutFlag_AUDIO_EFFECT_ONLY = (-2147483647 - 1)
};
enum : int32_t {
  PF_OutFlag2_NONE = 0, PF_OutFlag2_SUPPORTS_QUERY_DYNAMIC_FLAGS = 1, PF_OutFlag2_I_USE_3D_CAMERA = 2,
    PF_OutFlag2_I_USE_3D_LIGHTS = 4, PF_OutFlag2_PARAM_GROUP_START_COLLAPSED_FLAG = 8,
    PF_OutFlag2_I_AM_THREADSAFE = 16, PF_OutFlag2_CAN_COMBINE_WITH_DESTINATION = 32,
    PF_OutFlag2_DOESNT_NEED_EMPTY_PIXELS = 64, PF_OutFlag2_REVEALS_ZERO_ALPHA = 128,
    PF_OutFlag2_PRESERVES_FULLY_OPAQUE_PIXELS = 256, PF_OutFlag2_SUPPORTS_SMART_RENDER = 1024,
    PF_OutFlag2_RESERVED9 = 2048, PF_OutFlag2_FLOAT_COLOR_AWARE = 4096,
    PF_OutFlag2_I_USE_COLORSPACE_ENUMERATION = 8192, PF_OutFlag2_I_AM_DEPRECATED = 16384,
    PF_OutFlag2_PPRO_DO_NOT_CLONE_SEQUENCE_DATA_FOR_RENDER = 32768, PF_OutFlag2_RESERVED10 = 0x10000,
    PF_OutFlag2_AUTOMATIC_WIDE_TIME_INPUT = 0x20000, PF_OutFlag2_I_USE_TIMECODE = 0x40000,
    PF_OutFlag2_DEPENDS_ON_UNREFERENCED_MASKS = 0x80000, PF_OutFlag2_OUTPUT_IS_WATERMARKED = 0x100000,
    PF_OutFlag2_I_MIX_GUID_DEPENDENCIES = 0x200000, PF_OutFlag2_AE13_5_THREADSAFE = 0x400000,
    PF_OutFlag2_SUPPORTS_GET_FLATTENED_SEQUENCE_DATA = 0x800000, PF_OutFlag2_CUSTOM_UI_ASYNC_MANAGER = 0x1000000,
    PF_OutFlag2_SUPPORTS_GPU_RENDER_F32 = 0x2000000, PF_OutFlag2_RESERVED12 = 0x4000000,
    PF_OutFlag2_SUPPORTS_THREADED_RENDERING = 0x8000000, PF_OutFlag2_MUTABLE_RENDER_SEQUENCE_DATA_SLOWER = 0x10000000,
    PF_OutFlag2_SUPPORTS_DIRECTX_RENDERING = 0x20000000
};
enum : int32_t {
  PF_Cmd_ABOUT = 0, PF_Cmd_GLOBAL_SETUP = 1, PF_Cmd_UNUSED_0 = 2, PF_Cmd_GLOBAL_SETDOWN = 3, PF_Cmd_PARAMS_SETUP = 4,
    PF_Cmd_SEQUENCE_SETUP = 5, PF_Cmd_SEQUENCE_RESETUP = 6, PF_Cmd_SEQUENCE_FLATTEN = 7, PF_Cmd_SEQUENCE_SETDOWN = 8,
    PF_Cmd_DO_DIALOG = 9, PF_Cmd_FRAME_SETUP = 10, PF_Cmd_RENDER = 11, PF_Cmd_FRAME_SETDOWN = 12,
    PF_Cmd_USER_CHANGED_PARAM = 13, PF_Cmd_UPDATE_PARAMS_UI = 14, PF_Cmd_EVENT = 15,
    PF_Cmd_GET_EXTERNAL_DEPENDENCIES = 16, PF_Cmd_COMPLETELY_GENERAL = 17, PF_Cmd_QUERY_DYNAMIC_FLAGS = 18,
    PF_Cmd_AUDIO_RENDER = 19, PF_Cmd_AUDIO_SETUP = 20, PF_Cmd_AUDIO_SETDOWN = 21, PF_Cmd_ARBITRARY_CALLBACK = 22,
    PF_Cmd_SMART_PRE_RENDER = 23, PF_Cmd_SMART_RENDER = 24, PF_Cmd_RESERVED1 = 25, PF_Cmd_RESERVED2 = 26,
    PF_Cmd_RESERVED3 = 27, PF_Cmd_GET_FLATTENED_SEQUENCE_DATA = 28, PF_Cmd_TRANSLATE_PARAMS_TO_PREFS = 29,
    PF_Cmd_RESERVED4 = 30, PF_Cmd_SMART_RENDER_GPU = 31, PF_Cmd_GPU_DEVICE_SETUP = 32, PF_Cmd_GPU_DEVICE_SETDOWN = 33,
    PF_Cmd_NUM_CMDS = 34
};
enum : int32_t {
  PF_LayerDefault_MYSELF = -1, PF_LayerDefault_NONE = 0
};
enum : int32_t {
  PF_UNSIGNED_PCM = 0
};
enum : int32_t {
  PF_SIGNED_PCM = 1, PF_SIGNED_FLOAT = 2
};
enum : int32_t {
  PF_SSS_1 = 1, PF_SSS_2 = 2, PF_SSS_4 = 4
};
enum : int32_t {
  PF_ValueDisplayFlag_NONE = 0, PF_ValueDisplayFlag_PERCENT = 1, PF_ValueDisplayFlag_PIXEL = 2,
    PF_ValueDisplayFlag_RESERVED1 = 4, PF_ValueDisplayFlag_REVERSE = 8
};
enum : int32_t {
  PF_FSliderFlag_NONE = 0, PF_FSliderFlag_WANT_PHASE = 1
};
enum : int32_t {
  PF_MaskMode_NONE = 0, PF_MaskMode_ADD = 1, PF_MaskMode_SUBTRACT = 2, PF_MaskMode_INTERSECT = 3,
    PF_MaskMode_LIGHTEN = 4, PF_MaskMode_DARKEN = 5, PF_MaskMode_DIFFERENCE = 6, PF_MaskMode_ACCUM = 7
};
enum : int32_t {
  PF_Arbitrary_NEW_FUNC = 0, PF_Arbitrary_DISPOSE_FUNC = 1, PF_Arbitrary_COPY_FUNC = 2,
    PF_Arbitrary_FLAT_SIZE_FUNC = 3, PF_Arbitrary_FLATTEN_FUNC = 4, PF_Arbitrary_UNFLATTEN_FUNC = 5,
    PF_Arbitrary_INTERP_FUNC = 6, PF_Arbitrary_COMPARE_FUNC = 7, PF_Arbitrary_PRINT_SIZE_FUNC = 8,
    PF_Arbitrary_PRINT_FUNC = 9, PF_Arbitrary_SCAN_FUNC = 10
};
enum : int32_t {
  PF_ArbCompare_EQUAL = 0, PF_ArbCompare_LESS = 1, PF_ArbCompare_MORE = 2, PF_ArbCompare_NOT_EQUAL = 3
};
enum : int32_t {
  PF_PUI_NONE = 0, PF_PUI_TOPIC = 1, PF_PUI_CONTROL = 2, PF_PUI_STD_CONTROL_ONLY = 4, PF_PUI_NO_ECW_UI = 8,
    PF_PUI_ECW_SEPARATOR = 16, PF_PUI_DISABLED = 32, PF_PUI_DONT_ERASE_TOPIC = 64, PF_PUI_DONT_ERASE_CONTROL = 128,
    PF_PUI_RADIO_BUTTON = 256, PF_PUI_INVISIBLE = 512, PF_PUI_RESERVED = 1024
};
enum : int32_t {
  PF_ChangeFlag_NONE = 0, PF_ChangeFlag_CHANGED_VALUE = 1, PF_ChangeFlag_RESERVED = 2, PF_ChangeFlag_SET_TO_VARY = 4,
    PF_ChangeFlag_SET_TO_CONSTANT = 8
};
enum : int32_t {
  PF_ChannelMask_ALPHA = 1, PF_ChannelMask_RED = 2, PF_ChannelMask_GREEN = 4, PF_ChannelMask_BLUE = 8,
    PF_ChannelMask_ARGB = 15
};
enum : int32_t {
  PF_GPU_Framework_NONE = 0, PF_GPU_Framework_OPENCL = 1, PF_GPU_Framework_METAL = 2, PF_GPU_Framework_CUDA = 3,
    PF_GPU_Framework_DIRECTX = 4
};
enum : int32_t {
  PF_RenderOutputFlag_RETURNS_EXTRA_PIXELS = 1, PF_RenderOutputFlag_GPU_RENDER_POSSIBLE = 2,
    PF_RenderOutputFlag_RESERVED1 = 4
};
enum : int32_t {
  PF_CustomEFlag_NONE = 0, PF_CustomEFlag_COMP = 1, PF_CustomEFlag_LAYER = 2, PF_CustomEFlag_EFFECT = 4,
    PF_CustomEFlag_PREVIEW = 8
};
enum : int32_t {
  PF_Event_NONE = -1, PF_Event_NEW_CONTEXT = 0, PF_Event_ACTIVATE = 1, PF_Event_DO_CLICK = 2, PF_Event_DRAG = 3,
    PF_Event_DRAW = 4, PF_Event_DEACTIVATE = 5, PF_Event_CLOSE_CONTEXT = 6, PF_Event_IDLE = 7,
    PF_Event_KEYDOWN_OBSOLETE = 8, PF_Event_ADJUST_CURSOR = 9, PF_Event_KEYDOWN = 10, PF_Event_MOUSE_EXITED = 11,
    PF_Event_NUM_EVENTS = 12
};
enum : int32_t {
  PF_EO_NONE = 0, PF_EO_HANDLED_EVENT = 1, PF_EO_ALWAYS_UPDATE = 2, PF_EO_NEVER_UPDATE = 4, PF_EO_UPDATE_NOW = 8
};
enum : int32_t {
  PF_Xfer_NONE = -1, PF_Xfer_COPY = 0, PF_Xfer_BEHIND = 1, PF_Xfer_IN_FRONT = 2, PF_Xfer_DISSOLVE = 3,
    PF_Xfer_ADD = 4, PF_Xfer_MULTIPLY = 5, PF_Xfer_SCREEN = 6, PF_Xfer_OVERLAY = 7, PF_Xfer_SOFT_LIGHT = 8,
    PF_Xfer_HARD_LIGHT = 9, PF_Xfer_DARKEN = 10, PF_Xfer_LIGHTEN = 11, PF_Xfer_DIFFERENCE = 12, PF_Xfer_HUE = 13,
    PF_Xfer_SATURATION = 14, PF_Xfer_COLOR = 15, PF_Xfer_LUMINOSITY = 16, PF_Xfer_MULTIPLY_ALPHA = 17,
    PF_Xfer_MULTIPLY_ALPHA_LUMA = 18, PF_Xfer_MULTIPLY_NOT_ALPHA = 19, PF_Xfer_MULTIPLY_NOT_ALPHA_LUMA = 20,
    PF_Xfer_ADDITIVE_PREMUL = 21, PF_Xfer_ALPHA_ADD = 22, PF_Xfer_COLOR_DODGE = 23, PF_Xfer_COLOR_BURN = 24,
    PF_Xfer_EXCLUSION = 25, PF_Xfer_DIFFERENCE2 = 26, PF_Xfer_COLOR_DODGE2 = 27, PF_Xfer_COLOR_BURN2 = 28,
    PF_Xfer_LINEAR_DODGE = 29, PF_Xfer_LINEAR_BURN = 30, PF_Xfer_LINEAR_LIGHT = 31, PF_Xfer_VIVID_LIGHT = 32,
    PF_Xfer_PIN_LIGHT = 33, PF_Xfer_HARD_MIX = 34, PF_Xfer_LIGHTER_COLOR = 35, PF_Xfer_DARKER_COLOR = 36,
    PF_Xfer_SUBTRACT = 37, PF_Xfer_DIVIDE = 38, PF_Xfer_RESERVED0 = 39, PF_Xfer_RESERVED1 = 40,
    PF_Xfer_NUM_MODES = 41, PF_Xfer_TINT = 29, PF_Xfer_SHADE = 30, PF_Xfer_INTENSE_LIGHT = 32
};
enum : int32_t {
  PF_MaskFlag_NONE = 0, PF_MaskFlag_INVERTED = 1, PF_MaskFlag_LUMINANCE = 2
};
enum : int32_t {
  PF_Callback_NONE = 0, PF_Callback_BEGIN_SAMPLING = 1, PF_Callback_SUBPIXEL_SAMPLE = 2, PF_Callback_AREA_SAMPLE = 3,
    PF_Callback_OBSOLETE0 = 4, PF_Callback_END_SAMPLING = 5, PF_Callback_COMPOSITE_RECT = 6, PF_Callback_BLEND = 7,
    PF_Callback_CONVOLVE = 8, PF_Callback_COPY = 9, PF_Callback_FILL = 10, PF_Callback_GAUSSIAN = 11,
    PF_Callback_ITERATE = 12, PF_Callback_PREMUL = 13, PF_Callback_PREMUL_COLOR = 14, PF_Callback_RGB_TO_HLS = 15,
    PF_Callback_HLS_TO_RGB = 16, PF_Callback_RGB_TO_YIQ = 17, PF_Callback_YIQ_TO_RGB = 18, PF_Callback_LUMINANCE = 19,
    PF_Callback_HUE = 20, PF_Callback_LIGHTNESS = 21, PF_Callback_SATURATION = 22, PF_Callback_NEW_WORLD = 23,
    PF_Callback_DISPOSE_WORLD = 24, PF_Callback_ITERATE_ORIGIN = 25, PF_Callback_ITERATE_LUT = 26,
    PF_Callback_TRANSFER_RECT = 27, PF_Callback_TRANSFORM_WORLD = 28, PF_Callback_ITERATE_ORIGIN_NON_CLIP_SRC = 29,
    PF_Callback_ITERATE_GENERIC = 30, PF_Callback_SUBPIXEL_SAMPLE16 = 31, PF_Callback_AREA_SAMPLE16 = 32,
    PF_Callback_FILL16 = 33, PF_Callback_PREMUL_COLOR16 = 34, PF_Callback_ITERATE16 = 35,
    PF_Callback_ITERATE_ORIGIN16 = 36, PF_Callback_ITERATE_ORIGIN_NON_CLIP_SRC16 = 37,
    PF_Callback_ITERATE_GENERIC_NO_MAX_THREADS = 38, PF_Callback_ITERATE_NO_MAX_THREADS = 39,
    PF_Callback_ITERATE_ORIGIN_NO_MAX_THREADS = 40, PF_Callback_ITERATE_ORIGIN_NON_CLIP_SRC_NO_MAX_THREADS = 41,
    PF_Callback_ITERATE16_NO_MAX_THREADS = 42, PF_Callback_ITERATE_ORIGIN16_NO_MAX_THREADS = 43,
    PF_Callback_ITERATE_ORIGIN_NON_CLIP_SRC16_NO_MAX_THREADS = 44
};
enum : int32_t {
  PF_PlatData_MAIN_WND = 0, PF_PlatData_EXE_FILE_PATH_DEPRECATED = 1, PF_PlatData_RES_FILE_PATH_DEPRECATED = 2,
    PF_PlatData_RES_REFNUM = 3, PF_PlatData_RES_DLLINSTANCE = 4, PF_PlatData_SP_PLUG_REF = 5,
    PF_PlatData_BUNDLE_REF = 6, PF_PlatData_EXE_FILE_PATH_W = 7, PF_PlatData_RES_FILE_PATH_W = 8
};
enum : int32_t {
  PF_NewWorldFlag_NONE = 0, PF_NewWorldFlag_CLEAR_PIXELS = 1, PF_NewWorldFlag_DEEP_PIXELS = 2,
    PF_NewWorldFlag_RESERVED0 = 4, PF_NewWorldFlag_RESERVED1 = 8
};
enum : int32_t {
  PF_PixelFormat_ARGB32 = 1650946657, PF_PixelFormat_ARGB64 = 909206881, PF_PixelFormat_ARGB128 = 842229089,
    PF_PixelFormat_GPU_BGRA128 = 1094992704, PF_PixelFormat_RESERVED = 1631863616, PF_PixelFormat_BGRA32 = 1634887522,
    PF_PixelFormat_VUYA32 = 1635349878, PF_PixelFormat_NTSCDV25 = 846100068, PF_PixelFormat_PALDV25 = 846231140,
    PF_PixelFormat_INVALID = 1717854562, PF_PixelFormat_FORCE_LONG_INT = -1
};
enum : int32_t {
  AEGP_Platform_MAC = 0, AEGP_Platform_WIN = 1
};
enum : int32_t {
  AEGP_ProjBitDepth_8 = 0, AEGP_ProjBitDepth_16 = 1, AEGP_ProjBitDepth_32 = 2, AEGP_ProjBitDepth_NUM_VALID_DEPTHS = 3
};
enum : int32_t {
  AEGP_CameraType_NONE = -1, AEGP_CameraType_PERSPECTIVE = 0, AEGP_CameraType_ORTHOGRAPHIC = 1,
    AEGP_CameraType_NUM_TYPES = 2
};
enum : int32_t {
  AEGP_FilmSizeUnits_NONE = 0, AEGP_FilmSizeUnits_HORIZONTAL = 1, AEGP_FilmSizeUnits_VERTICAL = 2,
    AEGP_FilmSizeUnits_DIAGONAL = 3
};
enum : int32_t {
  AEGP_LightType_NONE = -1, AEGP_LightType_PARALLEL = 0, AEGP_LightType_SPOT = 1, AEGP_LightType_POINT = 2,
    AEGP_LightType_AMBIENT = 3, AEGP_LightType_ENVIRONMENT = 4, AEGP_LightType_NUM_TYPES = 5
};
enum : int32_t {
  AEGP_TimeDisplayType_TIMECODE = 0, AEGP_TimeDisplayType_FRAMES = 1, AEGP_TimeDisplayType_FEET_AND_FRAMES = 2
};
enum : int32_t {
  AEGP_TimeDisplay_TIMECODE = 0, AEGP_TimeDisplay_FRAMES = 1
};
enum : int32_t {
  AEGP_ItemType_NONE = 0, AEGP_ItemType_FOLDER = 1, AEGP_ItemType_COMP = 2, AEGP_ItemType_SOLID_defunct = 3,
    AEGP_ItemType_FOOTAGE = 4, AEGP_ItemType_NUM_TYPES1 = 5
};
enum : int32_t {
  AEGP_ItemFlag_MISSING = 1, AEGP_ItemFlag_HAS_PROXY = 2, AEGP_ItemFlag_USING_PROXY = 4,
    AEGP_ItemFlag_MISSING_PROXY = 8, AEGP_ItemFlag_HAS_VIDEO = 16, AEGP_ItemFlag_HAS_AUDIO = 32,
    AEGP_ItemFlag_STILL = 64, AEGP_ItemFlag_HAS_ACTIVE_AUDIO = 128
};
enum : int32_t {
  AEGP_PersistentType_MACHINE_SPECIFIC = 0, AEGP_PersistentType_MACHINE_INDEPENDENT = 1,
    AEGP_PersistentType_MACHINE_INDEPENDENT_RENDER = 2, AEGP_PersistentType_MACHINE_INDEPENDENT_OUTPUT = 3,
    AEGP_PersistentType_MACHINE_INDEPENDENT_COMPOSITION = 4, AEGP_PersistentType_MACHINE_SPECIFIC_TEXT = 5,
    AEGP_PersistentType_MACHINE_SPECIFIC_PAINT = 6, AEGP_PersistentType_MACHINE_SPECIFIC_EFFECTS = 7,
    AEGP_PersistentType_MACHINE_SPECIFIC_EXPRESSION_SNIPPETS = 8,
    AEGP_PersistentType_MACHINE_SPECIFIC_SCRIPT_SNIPPETS = 9, AEGP_PersistentType_NUMTYPES = 10
};
enum : int32_t {
  AEGP_CompFlag_SHOW_ALL_SHY = 1, AEGP_CompFlag_RESERVED_1 = 2, AEGP_CompFlag_RESERVED_2 = 4,
    AEGP_CompFlag_ENABLE_MOTION_BLUR = 8, AEGP_CompFlag_ENABLE_TIME_FILTER = 16, AEGP_CompFlag_GRID_TO_FRAMES = 32,
    AEGP_CompFlag_GRID_TO_FIELDS = 64, AEGP_CompFlag_USE_LOCAL_DSF = 128, AEGP_CompFlag_DRAFT_3D = 256,
    AEGP_CompFlag_SHOW_GRAPH = 512, AEGP_CompFlag_RESERVED_3 = 1024
};
enum : int32_t {
  AEGP_MemFlag_NONE = 0, AEGP_MemFlag_CLEAR = 1, AEGP_MemFlag_QUIET = 2
};
enum : int32_t {
  AEGP_TrackMatte_NO_TRACK_MATTE = 0, AEGP_TrackMatte_ALPHA = 1, AEGP_TrackMatte_NOT_ALPHA = 2,
    AEGP_TrackMatte_LUMA = 3, AEGP_TrackMatte_NOT_LUMA = 4
};
enum : int32_t {
  AEGP_LayerQual_NONE = -1, AEGP_LayerQual_WIREFRAME = 0, AEGP_LayerQual_DRAFT = 1, AEGP_LayerQual_BEST = 2
};
enum : int32_t {
  AEGP_LayerSamplingQual_BILINEAR = 0, AEGP_LayerSamplingQual_BICUBIC = 1
};
enum : int32_t {
  AEGP_LayerFlag_NONE = 0, AEGP_LayerFlag_VIDEO_ACTIVE = 1, AEGP_LayerFlag_AUDIO_ACTIVE = 2,
    AEGP_LayerFlag_EFFECTS_ACTIVE = 4, AEGP_LayerFlag_MOTION_BLUR = 8, AEGP_LayerFlag_FRAME_BLENDING = 16,
    AEGP_LayerFlag_LOCKED = 32, AEGP_LayerFlag_SHY = 64, AEGP_LayerFlag_COLLAPSE = 128,
    AEGP_LayerFlag_AUTO_ORIENT_ROTATION = 256, AEGP_LayerFlag_ADJUSTMENT_LAYER = 512,
    AEGP_LayerFlag_TIME_REMAPPING = 1024, AEGP_LayerFlag_LAYER_IS_3D = 2048, AEGP_LayerFlag_LOOK_AT_CAMERA = 4096,
    AEGP_LayerFlag_LOOK_AT_POI = 8192, AEGP_LayerFlag_SOLO = 16384, AEGP_LayerFlag_MARKERS_LOCKED = 32768,
    AEGP_LayerFlag_NULL_LAYER = 0x10000, AEGP_LayerFlag_HIDE_LOCKED_MASKS = 0x20000,
    AEGP_LayerFlag_GUIDE_LAYER = 0x40000, AEGP_LayerFlag_ADVANCED_FRAME_BLENDING = 0x80000,
    AEGP_LayerFlag_SUBLAYERS_RENDER_SEPARATELY = 0x100000, AEGP_LayerFlag_ENVIRONMENT_LAYER = 0x200000
};
enum : int32_t {
  AEGP_ObjectType_NONE = -1, AEGP_ObjectType_AV = 0, AEGP_ObjectType_LIGHT = 1, AEGP_ObjectType_CAMERA = 2,
    AEGP_ObjectType_TEXT = 3, AEGP_ObjectType_VECTOR = 4, AEGP_ObjectType_3D_MODEL = 5, AEGP_ObjectType_RESERVED1 = 6,
    AEGP_ObjectType_RESERVED2 = 7, AEGP_ObjectType_RESERVED3 = 8, AEGP_ObjectType_NUM_TYPES = 9
};
enum : int32_t {
  AEGP_LTimeMode_LayerTime = 0, AEGP_LTimeMode_CompTime = 1
};
enum : int32_t {
  AEGP_LayerStream_NONE = -1, AEGP_LayerStream_ANCHORPOINT = 0, AEGP_LayerStream_POSITION = 1,
    AEGP_LayerStream_SCALE = 2, AEGP_LayerStream_ROTATION = 3, AEGP_LayerStream_ROTATE_Z = 3,
    AEGP_LayerStream_OPACITY = 4, AEGP_LayerStream_AUDIO = 5, AEGP_LayerStream_MARKER = 6,
    AEGP_LayerStream_TIME_REMAP = 7, AEGP_LayerStream_ROTATE_X = 8, AEGP_LayerStream_ROTATE_Y = 9,
    AEGP_LayerStream_ORIENTATION = 10, AEGP_LayerStream_ZOOM = 11, AEGP_LayerStream_DEPTH_OF_FIELD = 12,
    AEGP_LayerStream_FOCUS_DISTANCE = 13, AEGP_LayerStream_APERTURE = 14, AEGP_LayerStream_BLUR_LEVEL = 15,
    AEGP_LayerStream_INTENSITY = 16, AEGP_LayerStream_COLOR = 17, AEGP_LayerStream_CONE_ANGLE = 18,
    AEGP_LayerStream_CONE_FEATHER = 19, AEGP_LayerStream_SHADOW_DARKNESS = 20, AEGP_LayerStream_SHADOW_DIFFUSION = 21,
    AEGP_LayerStream_ACCEPTS_SHADOWS = 22, AEGP_LayerStream_ACCEPTS_LIGHTS = 23, AEGP_LayerStream_AMBIENT_COEFF = 24,
    AEGP_LayerStream_DIFFUSE_COEFF = 25, AEGP_LayerStream_SPECULAR_INTENSITY = 26,
    AEGP_LayerStream_SPECULAR_SHININESS = 27, AEGP_LayerStream_CASTS_SHADOWS = 28,
    AEGP_LayerStream_LIGHT_TRANSMISSION = 29, AEGP_LayerStream_METAL = 30, AEGP_LayerStream_SOURCE_TEXT = 31,
    AEGP_LayerStream_IRIS_SHAPE = 32, AEGP_LayerStream_IRIS_ROTATION = 33, AEGP_LayerStream_IRIS_ROUNDNESS = 34,
    AEGP_LayerStream_IRIS_ASPECT_RATIO = 35, AEGP_LayerStream_IRIS_DIFFRACTION_FRINGE = 36,
    AEGP_LayerStream_IRIS_HIGHLIGHT_GAIN = 37, AEGP_LayerStream_IRIS_HIGHLIGHT_THRESHOLD = 38,
    AEGP_LayerStream_IRIS_HIGHLIGHT_SATURATION = 39, AEGP_LayerStream_LIGHT_FALLOFF_TYPE = 40,
    AEGP_LayerStream_LIGHT_FALLOFF_START = 41, AEGP_LayerStream_LIGHT_FALLOFF_DISTANCE = 42,
    AEGP_LayerStream_REFLECTION_INTENSITY = 43, AEGP_LayerStream_REFLECTION_SHARPNESS = 44,
    AEGP_LayerStream_REFLECTION_ROLLOFF = 45, AEGP_LayerStream_TRANSPARENCY_COEFF = 46,
    AEGP_LayerStream_TRANSPARENCY_ROLLOFF = 47, AEGP_LayerStream_INDEX_OF_REFRACTION = 48,
    AEGP_LayerStream_EXTRUSION_BEVEL_STYLE = 49, AEGP_LayerStream_EXTRUSION_BEVEL_DIRECTION = 50,
    AEGP_LayerStream_EXTRUSION_BEVEL_DEPTH = 51, AEGP_LayerStream_EXTRUSION_HOLE_BEVEL_DEPTH = 52,
    AEGP_LayerStream_EXTRUSION_DEPTH = 53, AEGP_LayerStream_PLANE_CURVATURE = 54,
    AEGP_LayerStream_PLANE_SUBDIVISION = 55, AEGP_LayerStream_LIGHT_BACKGROUND_VISIBLE = 56,
    AEGP_LayerStream_LIGHT_BACKGROUND_OPACITY = 57, AEGP_LayerStream_LIGHT_BACKGROUND_BLUR = 58,
    AEGP_LayerStream_SHADOW_COLOR = 59, AEGP_LayerStream_NUMTYPES = 60, AEGP_LayerStream_BEGIN = 0,
    AEGP_LayerStream_END = 60
};
enum : int32_t {
  AEGP_MaskStream_OUTLINE = 400, AEGP_MaskStream_OPACITY = 401, AEGP_MaskStream_FEATHER = 402,
    AEGP_MaskStream_EXPANSION = 403, AEGP_MaskStream_BEGIN = 400, AEGP_MaskStream_END = 404
};
enum : int32_t {
  AEGP_StreamFlag_NONE = 0, AEGP_StreamFlag_HAS_MIN = 1, AEGP_StreamFlag_HAS_MAX = 2, AEGP_StreamFlag_IS_SPATIAL = 4
};
enum : int32_t {
  AEGP_KeyInterp_NONE = 0, AEGP_KeyInterp_LINEAR = 1, AEGP_KeyInterp_BEZIER = 2, AEGP_KeyInterp_HOLD = 3
};
enum : int32_t {
  AEGP_KeyInterpMask_NONE = 0, AEGP_KeyInterpMask_LINEAR = 1, AEGP_KeyInterpMask_BEZIER = 2,
    AEGP_KeyInterpMask_HOLD = 4, AEGP_KeyInterpMask_CUSTOM = 8, AEGP_KeyInterpMask_ANY = 65535
};
enum : int32_t {
  AEGP_StreamType_NO_DATA = 0, AEGP_StreamType_ThreeD_SPATIAL = 1, AEGP_StreamType_ThreeD = 2,
    AEGP_StreamType_TwoD_SPATIAL = 3, AEGP_StreamType_TwoD = 4, AEGP_StreamType_OneD = 5, AEGP_StreamType_COLOR = 6,
    AEGP_StreamType_ARB = 7, AEGP_StreamType_MARKER = 8, AEGP_StreamType_LAYER_ID = 9, AEGP_StreamType_MASK_ID = 10,
    AEGP_StreamType_MASK = 11, AEGP_StreamType_TEXT_DOCUMENT = 12
};
enum : int32_t {
  AEGP_StreamGroupingType_NONE = -1, AEGP_StreamGroupingType_LEAF = 0, AEGP_StreamGroupingType_NAMED_GROUP = 1,
    AEGP_StreamGroupingType_INDEXED_GROUP = 2
};
enum : int32_t {
  AEGP_DynStreamFlag_ACTIVE_EYEBALL = 1, AEGP_DynStreamFlag_HIDDEN = 2, AEGP_DynStreamFlag_DISABLED = 16,
    AEGP_DynStreamFlag_ELIDED = 32, AEGP_DynStreamFlag_SHOWN_WHEN_EMPTY = 1024,
    AEGP_DynStreamFlag_SKIP_REVEAL_WHEN_UNHIDDEN = 0x10000
};
enum : int32_t {
  AEGP_EffectFlags_NONE = 0, AEGP_EffectFlags_ACTIVE = 1, AEGP_EffectFlags_AUDIO_ONLY = 2,
    AEGP_EffectFlags_AUDIO_TOO = 4, AEGP_EffectFlags_MISSING = 8
};
enum : int32_t {
  AEGP_MaskMBlur_SAME_AS_LAYER = 0, AEGP_MaskMBlur_OFF = 1, AEGP_MaskMBlur_ON = 2
};
enum : int32_t {
  AEGP_MaskFeatherFalloff_SMOOTH = 0, AEGP_MaskFeatherFalloff_LINEAR = 1
};
enum : int32_t {
  AEGP_MaskFeatherInterp_NORMAL = 0, AEGP_MaskFeatherInterp_HOLD_CW = 1
};
enum : int32_t {
  AEGP_MaskFeatherType_OUTER = 0, AEGP_MaskFeatherType_INNER = 1
};
enum : int32_t {
  AEGP_WorldType_NONE = 0, AEGP_WorldType_8 = 1, AEGP_WorldType_16 = 2, AEGP_WorldType_32 = 3
};
enum : int32_t {
  AEGP_MatteMode_STRAIGHT = 0, AEGP_MatteMode_PREMUL_BLACK = 1, AEGP_MatteMode_PREMUL_BG_COLOR = 2
};
constexpr double PF_HALF_PI = 1.5707963267948966;

// --- Types ---

struct AEGP_CameraSuite1; struct AEGP_CameraSuite2; struct AEGP_ColorSettingsSuite1; struct AEGP_ColorSettingsSuite2;
    struct AEGP_ColorSettingsSuite3; struct AEGP_ColorSettingsSuite4; struct AEGP_ColorSettingsSuite5;
    struct AEGP_ColorSettingsSuite6; struct AEGP_ColorVal; struct AEGP_CommandSuite1; struct AEGP_CompSuite1;
    struct AEGP_CompSuite10; struct AEGP_CompSuite11; struct AEGP_CompSuite12; struct AEGP_CompSuite2;
    struct AEGP_CompSuite3; struct AEGP_CompSuite4; struct AEGP_CompSuite5; struct AEGP_CompSuite6;
    struct AEGP_CompSuite7; struct AEGP_CompSuite8; struct AEGP_CompSuite9; struct AEGP_ComputeCacheCallbacks;
    struct AEGP_ComputeCacheSuite1; struct AEGP_DownsampleFactor; struct AEGP_DynamicStreamSuite1;
    struct AEGP_DynamicStreamSuite2; struct AEGP_DynamicStreamSuite3; struct AEGP_DynamicStreamSuite4;
    struct AEGP_EffectSuite1; struct AEGP_EffectSuite2; struct AEGP_EffectSuite3; struct AEGP_EffectSuite4;
    struct AEGP_EffectSuite5; struct AEGP_ErrReportState; struct AEGP_GUID; struct AEGP_HashSuite1;
    struct AEGP_ItemSuite1; struct AEGP_ItemSuite2; struct AEGP_ItemSuite3; struct AEGP_ItemSuite4;
    struct AEGP_ItemSuite5; struct AEGP_ItemSuite6; struct AEGP_ItemSuite7; struct AEGP_ItemSuite8;
    struct AEGP_ItemSuite9; struct AEGP_IterateSuite1; struct AEGP_IterateSuite2; struct AEGP_KeyframeEase;
    struct AEGP_KeyframeSuite1; struct AEGP_KeyframeSuite2; struct AEGP_KeyframeSuite3; struct AEGP_KeyframeSuite4;
    struct AEGP_KeyframeSuite5; struct AEGP_LayerRenderOptionsSuite1; struct AEGP_LayerRenderOptionsSuite2;
    struct AEGP_LayerSuite1; struct AEGP_LayerSuite2; struct AEGP_LayerSuite3; struct AEGP_LayerSuite4;
    struct AEGP_LayerSuite5; struct AEGP_LayerSuite6; struct AEGP_LayerSuite7; struct AEGP_LayerSuite8;
    struct AEGP_LayerSuite9; struct AEGP_LayerTransferMode; struct AEGP_LightSuite1; struct AEGP_LightSuite2;
    struct AEGP_LightSuite3; struct AEGP_MarkerVal; struct AEGP_MaskFeather; struct AEGP_MaskOutlineSuite1;
    struct AEGP_MaskOutlineSuite2; struct AEGP_MaskOutlineSuite3; struct AEGP_MaskSuite1; struct AEGP_MaskSuite2;
    struct AEGP_MaskSuite3; struct AEGP_MaskSuite4; struct AEGP_MaskSuite5; struct AEGP_MaskSuite6;
    struct AEGP_MathSuite1; struct AEGP_MemorySuite1; struct AEGP_PFInterfaceSuite1; struct AEGP_PersistentDataSuite3;
    struct AEGP_PersistentDataSuite4; struct AEGP_ProjSuite5; struct AEGP_ProjSuite6; struct AEGP_RenderOptionsSuite1;
    struct AEGP_RenderOptionsSuite2; struct AEGP_RenderOptionsSuite3; struct AEGP_RenderOptionsSuite4;
    struct AEGP_RenderSuite1; struct AEGP_RenderSuite2; struct AEGP_RenderSuite3; struct AEGP_RenderSuite4;
    struct AEGP_RenderSuite5; struct AEGP_SoundDataFormat; struct AEGP_StreamSuite1; struct AEGP_StreamSuite2;
    struct AEGP_StreamSuite3; struct AEGP_StreamSuite4; struct AEGP_StreamSuite5; struct AEGP_StreamSuite6;
    union AEGP_StreamVal; union AEGP_StreamVal2; struct AEGP_StreamValue; struct AEGP_StreamValue2;
    struct AEGP_ThreeDVal; struct AEGP_TimeDisplay2; struct AEGP_TimeDisplay3; struct AEGP_TwoDVal;
    struct AEGP_UtilitySuite1; struct AEGP_UtilitySuite2; struct AEGP_UtilitySuite3; struct AEGP_UtilitySuite4;
    struct AEGP_UtilitySuite5; struct AEGP_UtilitySuite6; struct AEGP_WorldSuite1; struct AEGP_WorldSuite2;
    struct AEGP_WorldSuite3; struct A_FloatPoint; struct A_FloatPoint3; struct A_FloatRect; struct A_LRect;
    struct A_Matrix3; struct A_Matrix4; struct A_Ratio; struct A_Time; struct PFAppSuite4; struct PFAppSuite5;
    struct PFAppSuite6; struct PF_ANSICallbacksBlock; struct PF_ANSICallbacksSuite1; struct PF_AdjustCursorEventInfo;
    struct PF_AdvAppSuite1; struct PF_AdvAppSuite2; struct PF_AdvItemSuite1; struct PF_AdvTimeSuite1;
    struct PF_AdvTimeSuite2; struct PF_AdvTimeSuite3; struct PF_AdvTimeSuite4; struct PF_AngleDef;
    struct PF_AngleParamSuite1; struct PF_AppPersonalTextInfo; struct PF_App_Color; struct PF_ArbParamsExtra;
    struct PF_ArbitraryDef; struct PF_BatchSamplingSuite1; struct PF_ButtonDef; struct PF_ChannelChunk;
    struct PF_ChannelDesc; struct PF_ChannelRef; struct PF_ChannelSuite1; struct PF_CheckBoxDef;
    struct PF_CheckoutResult; struct PF_ColorCallbacks; struct PF_ColorCallbacks16Suite1;
    struct PF_ColorCallbacksFloatSuite1; struct PF_ColorCallbacksSuite1; struct PF_ColorDef;
    struct PF_ColorParamSuite1; struct PF_CompositeMode; struct PF_Context; struct PF_DoClickEventInfo;
    struct PF_DrawEventInfo; struct PF_EffectCustomUISuite1; struct PF_EffectCustomUISuite2;
    struct PF_EffectSequenceDataSuite1; struct PF_EffectUISuite1; struct PF_EffectWindowInfo;
    struct PF_EventCallbacks; struct PF_EventExtra; union PF_EventUnion; struct PF_FillMatteSuite2;
    struct PF_FixedPoint; struct PF_FixedSliderDef; struct PF_FloatMatrix; struct PF_FloatSliderDef;
    struct PF_FontName; struct PF_GPUDeviceInfo; struct PF_GPUDeviceSetdownExtra; struct PF_GPUDeviceSetdownInput;
    struct PF_GPUDeviceSetupExtra; struct PF_GPUDeviceSetupInput; struct PF_GPUDeviceSetupOutput;
    struct PF_GPUDeviceSuite1; struct PF_HandleSuite1; struct PF_HelperSuite1; struct PF_HelperSuite2;
    struct PF_InData; struct PF_InteractCallbacks; struct PF_Iterate8Suite1; struct PF_Iterate8Suite2;
    struct PF_KeyDownEvent; struct PF_LRect; struct PF_LayerDef; struct PF_MaskWorld; struct PF_OutData;
    struct PF_ParamDef; union PF_ParamDefUnion; struct PF_ParamUtilsSuite1; struct PF_ParamUtilsSuite3;
    struct PF_PathDataSuite1; struct PF_PathDef; struct PF_PathOutline; struct PF_PathQuerySuite1;
    struct PF_PathSegPrep; struct PF_PathVertex; struct PF_Pixel; struct PF_Pixel16; struct PF_PixelDataSuite1;
    struct PF_PixelDataSuite2; struct PF_PixelFloat; struct PF_Point; struct PF_Point3DDef; struct PF_PointDef;
    struct PF_PointParamSuite1; struct PF_PopupDef; struct PF_PreRenderCallbacks; struct PF_PreRenderExtra;
    struct PF_PreRenderInput; struct PF_PreRenderOutput; struct PF_ProgressInfo; struct PF_RationalScale;
    struct PF_RenderRequest; struct PF_SampPB; struct PF_Sampling16Suite1; struct PF_Sampling8Suite1;
    struct PF_SamplingFloatSuite1; struct PF_SliderDef; struct PF_SmartRenderCallbacks; struct PF_SmartRenderExtra;
    struct PF_SmartRenderInput; struct PF_SoundFormatInfo; struct PF_SoundWorld; struct PF_SpecVersion;
    struct PF_State; struct PF_TimeDisplayPref; struct PF_TimeDisplayPrefVersion2; struct PF_TimeDisplayPrefVersion3;
    struct PF_UserChangedParamExtra; struct PF_WorldSuite1; struct PF_WorldSuite2; struct PF_WorldTransformSuite1;
    struct PF_YouMustCastThisToActualFunctionType; struct PF_iterate16Suite1; struct PF_iterate16Suite2;
    struct PF_iterateFloatSuite1; struct PF_iterateFloatSuite2; struct PR_RenderContext; struct SPBasicSuite;
    struct _AEGP_AddKeyframesInfo; struct _AEGP_AsyncFrameRequestRefcon; struct _AEGP_CancelRefcon;
    struct _AEGP_Collection; struct _AEGP_Collection2; struct _AEGP_ColorProfile; struct _AEGP_Comp;
    struct _AEGP_Effect; struct _AEGP_FrameReceipt; struct _AEGP_GlobalRefcon; struct _AEGP_Guid; struct _AEGP_Item;
    struct _AEGP_ItemView; struct _AEGP_Layer; struct _AEGP_LayerRenderOptions; struct _AEGP_MarkerVal;
    struct _AEGP_Mask; struct _AEGP_MaskOutline; struct _AEGP_PersistentBlob; struct _AEGP_PlatformWorld;
    struct _AEGP_Project; struct _AEGP_RenderOptions; struct _AEGP_SoundData; struct _AEGP_TextDocument;
    struct _AEGP_TimeStamp; struct _AEGP_World; struct _AEGPp_Stream; struct _DRAWBOT_DrawRef;
    struct _PF_AppProgressDialog; struct _PF_AsyncManager; struct _PF_ContextRefcon; struct _PF_CustomUIInfo;
    struct _PF_LayerAudio; struct _PF_OpaqueBlendingTables; struct _PF_UtilCallbacks; struct _Up_OpaqueMem;

typedef PF_ProgressInfo* PF_ProgPtr;
typedef int32_t A_long;
typedef A_long PF_ParamIndex;
typedef uint32_t A_u_long;
typedef A_long PF_Err;
typedef PF_ParamDef* PF_ParamDefPtr;
typedef _PF_CustomUIInfo PF_CustomUIInfo;
typedef A_u_long PF_UFixed;
typedef _PF_LayerAudio* PF_LayerAudio;
typedef void* PF_SndSamplePtr;
struct PF_InteractCallbacks {
  PF_Err (*checkout_param)(PF_ProgPtr, PF_ParamIndex, A_long, A_long, A_u_long, PF_ParamDef*);
  PF_Err (*checkin_param)(PF_ProgPtr, PF_ParamDef*);
  PF_Err (*add_param)(PF_ProgPtr, PF_ParamIndex, PF_ParamDefPtr);
  PF_Err (*abort)(PF_ProgPtr);
  PF_Err (*progress)(PF_ProgPtr, A_long, A_long);
  PF_Err (*register_ui)(PF_ProgPtr, PF_CustomUIInfo*);
  PF_Err (*checkout_layer_audio)(PF_ProgPtr, PF_ParamIndex, A_long, A_long, A_u_long, PF_UFixed, A_long, A_long, A_long, PF_LayerAudio*);
  PF_Err (*checkin_layer_audio)(PF_ProgPtr, PF_LayerAudio);
  PF_Err (*get_audio_data)(PF_ProgPtr, PF_LayerAudio, PF_SndSamplePtr*, A_long*, PF_UFixed*, A_long*, A_long*, A_long*);
  void* reserved_str[3];
  void* reserved[10];
};
typedef A_long PF_Quality;
typedef short A_short;
struct PF_SpecVersion {
  A_short major;
  A_short minor;
};
typedef A_long A_AppID;
typedef A_long PF_Field;
typedef A_long PF_Fixed;
struct PF_LRect {
  A_long left;
  A_long top;
  A_long right;
  A_long bottom;
};
typedef PF_LRect PF_Rect;
struct PF_RationalScale {
  A_long num;
  A_u_long den;
};
typedef A_long PF_InFlags;
typedef void** PF_Handle;
typedef double A_FpLong;
typedef A_FpLong PF_FpLong;
typedef A_short PF_SoundChannels;
typedef A_short PF_SoundFormat;
typedef A_short PF_SoundSampleSize;
struct PF_SoundFormatInfo {
  PF_FpLong rateF;
  PF_SoundChannels num_channels;
  PF_SoundFormat format;
  PF_SoundSampleSize sample_size;
};
struct PF_SoundWorld {
  PF_SoundFormatInfo fi;
  A_long num_samples;
  void* dataP;
};
struct PF_InData {
  PF_InteractCallbacks inter;
  _PF_UtilCallbacks* utils;
  PF_ProgPtr effect_ref;
  PF_Quality quality;
  PF_SpecVersion version;
  A_long serial_num;
  A_AppID appl_id;
  A_long num_params;
  A_long reserved;
  A_long what_cpu;
  A_long what_fpu;
  A_long current_time;
  A_long time_step;
  A_long total_time;
  A_long local_time_step;
  A_u_long time_scale;
  PF_Field field;
  PF_Fixed shutter_angle;
  A_long width;
  A_long height;
  PF_Rect extent_hint;
  A_long output_origin_x;
  A_long output_origin_y;
  PF_RationalScale downsample_x;
  PF_RationalScale downsample_y;
  PF_RationalScale pixel_aspect_ratio;
  PF_InFlags in_flags;
  PF_Handle global_data;
  PF_Handle sequence_data;
  PF_Handle frame_data;
  A_long start_sampL;
  A_long dur_sampL;
  A_long total_sampL;
  PF_SoundWorld src_snd;
  SPBasicSuite* pica_basicP;
  A_long pre_effect_source_origin_x;
  A_long pre_effect_source_origin_y;
  PF_Fixed shutter_phase;
};
typedef A_long PF_ChangeFlags;
typedef A_long PF_ParamUIFlags;
typedef A_long PF_ParamType;
typedef char A_char;
typedef A_long PF_ParamFlags;
typedef A_long PF_WorldFlags;
typedef PF_Pixel* PF_PixelPtr;
typedef PF_Rect PF_UnionableRect;
struct PF_LayerDef {
  void* reserved0;
  void* reserved1;
  PF_WorldFlags world_flags;
  PF_PixelPtr data;
  A_long rowbytes;
  A_long width;
  A_long height;
  PF_UnionableRect extent_hint;
  void* platform_ref;
  A_long reserved_long1;
  void* reserved_long4;
  PF_RationalScale pix_aspect_ratio;
  void* reserved_long2;
  A_long origin_x;
  A_long origin_y;
  A_long reserved_long3;
  A_long dephault;
};
typedef A_long PF_ParamValue;
struct PF_SliderDef {
  PF_ParamValue value;
  A_char value_str[32];
  A_char value_desc[32];
  PF_ParamValue valid_min;
  PF_ParamValue valid_max;
  PF_ParamValue slider_min;
  PF_ParamValue slider_max;
  PF_ParamValue dephault;
};
typedef A_short PF_Precision;
typedef A_short PF_ValueDisplayFlags;
struct PF_FixedSliderDef {
  PF_Fixed value;
  A_char value_str[32];
  A_char value_desc[32];
  PF_Fixed valid_min;
  PF_Fixed valid_max;
  PF_Fixed slider_min;
  PF_Fixed slider_max;
  PF_Fixed dephault;
  PF_Precision precision;
  PF_ValueDisplayFlags display_flags;
};
struct PF_AngleDef {
  PF_Fixed value;
  PF_Fixed dephault;
  PF_Fixed valid_min;
  PF_Fixed valid_max;
};
typedef A_char PF_Boolean;
struct PF_CheckBoxDef {
  PF_ParamValue value;
  PF_Boolean dephault;
  A_char reserved;
  A_short reserved1;
  union {
    const A_char* nameptr;
  } u;
};
typedef unsigned char A_u_char;
struct PF_Pixel {
  A_u_char alpha;
  A_u_char red;
  A_u_char green;
  A_u_char blue;
};
typedef PF_Pixel PF_UnionablePixel;
struct PF_ColorDef {
  PF_UnionablePixel value;
  PF_UnionablePixel dephault;
};
struct PF_PointDef {
  PF_Fixed x_value;
  PF_Fixed y_value;
  A_char reserved[3];
  PF_Boolean restrict_bounds;
  PF_Fixed x_dephault;
  PF_Fixed y_dephault;
};
struct PF_PopupDef {
  PF_ParamValue value;
  A_short num_choices;
  A_short dephault;
  union {
    const A_char* namesptr;
  } u;
};
typedef float A_FpShort;
typedef A_FpShort PF_FpShort;
typedef A_u_long PF_FSliderFlags;
struct PF_FloatSliderDef {
  PF_FpLong value;
  PF_FpLong phase;
  A_char value_desc[32];
  PF_FpShort valid_min;
  PF_FpShort valid_max;
  PF_FpShort slider_min;
  PF_FpShort slider_max;
  PF_FpShort dephault;
  PF_Precision precision;
  PF_ValueDisplayFlags display_flags;
  PF_FSliderFlags fs_flags;
  PF_FpShort curve_tolerance;
  PF_Boolean useExponent;
  PF_FpShort exponent;
};
typedef PF_Handle PF_ArbitraryH;
struct PF_ArbitraryDef {
  A_short id;
  A_short pad;
  PF_ArbitraryH dephault;
  PF_ArbitraryH value;
  void* refconPV;
};
typedef A_u_long PF_PathID;
struct PF_PathDef {
  PF_PathID path_id;
  A_long reserved0;
  A_long dephault;
};
struct PF_ButtonDef {
  PF_ParamValue value;
  union {
    const A_char* namesptr;
  } u;
};
struct PF_Point3DDef {
  PF_FpLong x_value;
  PF_FpLong y_value;
  PF_FpLong z_value;
  PF_FpLong x_dephault;
  PF_FpLong y_dephault;
  PF_FpLong z_dephault;
  char reserved[16];
};
union PF_ParamDefUnion {
  PF_LayerDef ld;
  PF_SliderDef sd;
  PF_FixedSliderDef fd;
  PF_AngleDef ad;
  PF_CheckBoxDef bd;
  PF_ColorDef cd;
  PF_PointDef td;
  PF_PopupDef pd;
  PF_FloatSliderDef fs_d;
  PF_ArbitraryDef arb_d;
  PF_PathDef path_d;
  PF_ButtonDef button_d;
  PF_Point3DDef point3d_d;
};
struct PF_ParamDef {
  union {
    A_long id;
    PF_ChangeFlags change_flags;
  } uu;
  PF_ParamUIFlags ui_flags;
  A_short ui_width;
  A_short ui_height;
  PF_ParamType param_type;
  A_char name_do_not_use_directly[32];
  PF_ParamFlags flags;
  A_long unused;
  PF_ParamDefUnion u;
};
typedef A_long PF_CustomEventFlags;
typedef A_long PF_UIAlignment;
struct _PF_CustomUIInfo {
  A_long reserved;
  PF_CustomEventFlags events;
  A_long comp_ui_width;
  A_long comp_ui_height;
  PF_UIAlignment comp_ui_alignment;
  A_long layer_ui_width;
  A_long layer_ui_height;
  PF_UIAlignment layer_ui_alignment;
  A_long preview_ui_width;
  A_long preview_ui_height;
  PF_UIAlignment preview_ui_alignment;
};
typedef A_long PF_ModeFlags;
typedef PF_LayerDef PF_EffectWorld;
typedef A_long PF_TransferMode;
typedef PF_TransferMode PF_XferMode;
typedef A_u_long PF_KernelFlags;
typedef PF_Err (*PF_IteratePixel8Func)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*);
typedef A_long PF_NewWorldFlags;
typedef unsigned long long A_u_longlong;
typedef A_long PF_CallbackID;
typedef PF_YouMustCastThisToActualFunctionType* PF_CallbackFunc;
struct PF_ANSICallbacksBlock {
  A_FpLong (*atan)(A_FpLong);
  A_FpLong (*atan2)(A_FpLong, A_FpLong);
  A_FpLong (*ceil)(A_FpLong);
  A_FpLong (*cos)(A_FpLong);
  A_FpLong (*exp)(A_FpLong);
  A_FpLong (*fabs)(A_FpLong);
  A_FpLong (*floor)(A_FpLong);
  A_FpLong (*fmod)(A_FpLong, A_FpLong);
  A_FpLong (*hypot)(A_FpLong, A_FpLong);
  A_FpLong (*log)(A_FpLong);
  A_FpLong (*log10)(A_FpLong);
  A_FpLong (*pow)(A_FpLong, A_FpLong);
  A_FpLong (*sin)(A_FpLong);
  A_FpLong (*sqrt)(A_FpLong);
  A_FpLong (*tan)(A_FpLong);
  int (*sprintf)(A_char*, const A_char*, ...);
  A_char* (*strcpy)(A_char*, const A_char*);
  A_FpLong (*asin)(A_FpLong);
  A_FpLong (*acos)(A_FpLong);
  A_long unused_longA[1];
};
struct PF_ColorCallbacks {
  PF_Err (*RGBtoHLS)(PF_ProgPtr, PF_Pixel*, PF_Fixed*);
  PF_Err (*HLStoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel*);
  PF_Err (*RGBtoYIQ)(PF_ProgPtr, PF_Pixel*, PF_Fixed*);
  PF_Err (*YIQtoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel*);
  PF_Err (*Luminance)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Hue)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Lightness)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Saturation)(PF_ProgPtr, PF_Pixel*, A_long*);
};
typedef A_long PF_PlatDataID;
typedef PF_Err (*PF_IteratePixel16Func)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*);
typedef PF_Pixel PF_Pixel8;
struct _PF_UtilCallbacks {
  PF_Err (*begin_sampling)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_SampPB*);
  PF_Err (*subpixel_sample)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel*);
  PF_Err (*area_sample)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel*);
  void* get_batch_func_is_deprecated;
  PF_Err (*end_sampling)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_SampPB*);
  PF_Err (*composite_rect)(PF_ProgPtr, PF_Rect*, A_long, PF_EffectWorld*, A_long, A_long, PF_Field, PF_XferMode, PF_EffectWorld*);
  PF_Err (*blend)(PF_ProgPtr, const PF_EffectWorld*, const PF_EffectWorld*, PF_Fixed, PF_EffectWorld*);
  PF_Err (*convolve)(PF_ProgPtr, PF_EffectWorld*, const PF_Rect*, PF_KernelFlags, A_long, void*, void*, void*, void*, PF_EffectWorld*);
  PF_Err (*copy)(PF_ProgPtr, PF_EffectWorld*, PF_EffectWorld*, PF_Rect*, PF_Rect*);
  PF_Err (*fill)(PF_ProgPtr, const PF_Pixel*, const PF_Rect*, PF_EffectWorld*);
  PF_Err (*gaussian_kernel)(PF_ProgPtr, A_FpLong, PF_KernelFlags, A_FpLong, A_long*, void*);
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_IteratePixel8Func, PF_EffectWorld*);
  PF_Err (*premultiply)(PF_ProgPtr, A_long, PF_EffectWorld*);
  PF_Err (*premultiply_color)(PF_ProgPtr, PF_EffectWorld*, const PF_Pixel*, A_long, PF_EffectWorld*);
  PF_Err (*new_world)(PF_ProgPtr, A_long, A_long, PF_NewWorldFlags, PF_EffectWorld*);
  PF_Err (*dispose_world)(PF_ProgPtr, PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixel8Func, PF_EffectWorld*);
  PF_Err (*iterate_lut)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, A_u_char*, A_u_char*, A_u_char*, A_u_char*, PF_EffectWorld*);
  PF_Err (*transfer_rect)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_Field, const PF_Rect*, const PF_EffectWorld*, const PF_CompositeMode*, const PF_MaskWorld*, A_long, A_long, PF_EffectWorld*);
  PF_Err (*transform_world)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_Field, const PF_EffectWorld*, const PF_CompositeMode*, const PF_MaskWorld*, const PF_FloatMatrix*, A_long, PF_Boolean, const PF_Rect*, PF_EffectWorld*);
  PF_Handle (*host_new_handle)(A_u_longlong);
  void* (*host_lock_handle)(PF_Handle);
  void (*host_unlock_handle)(PF_Handle);
  void (*host_dispose_handle)(PF_Handle);
  PF_Err (*get_callback_addr)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_CallbackID, PF_CallbackFunc*);
  PF_Err (*app)(PF_ProgPtr, A_long, ...);
  PF_ANSICallbacksBlock ansi;
  PF_ColorCallbacks colorCB;
  PF_Err (*get_platform_data)(PF_ProgPtr, PF_PlatDataID, void*);
  A_u_longlong (*host_get_handle_size)(PF_Handle);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixel8Func, PF_EffectWorld*);
  PF_Err (*iterate_generic)(A_long, void*, PF_Err (*)(void*, A_long, A_long, A_long));
  PF_Err (*host_resize_handle)(A_u_longlong, PF_Handle*);
  PF_Err (*subpixel_sample16)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel16*);
  PF_Err (*area_sample16)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel16*);
  PF_Err (*fill16)(PF_ProgPtr, const PF_Pixel16*, const PF_Rect*, PF_EffectWorld*);
  PF_Err (*premultiply_color16)(PF_ProgPtr, PF_EffectWorld*, const PF_Pixel16*, A_long, PF_EffectWorld*);
  PF_Err (*iterate16)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_IteratePixel16Func, PF_EffectWorld*);
  PF_Err (*iterate_origin16)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixel16Func, PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src16)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixel16Func, PF_EffectWorld*);
  PF_Err (*get_pixel_data8)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel8**);
  PF_Err (*get_pixel_data16)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel16**);
  A_long reserved[1];
};
typedef int32_t int32;
typedef int32 SPErr;
typedef int32 SPBoolean;
struct SPBasicSuite {
  SPErr (*AcquireSuite)(const char*, int32, const void**);
  SPErr (*ReleaseSuite)(const char*, int32);
  SPBoolean (*IsEqual)(const char*, const char*);
  SPErr (*AllocateBlock)(size_t, void**);
  SPErr (*FreeBlock)(void*);
  SPErr (*ReallocateBlock)(void*, size_t, void**);
  SPErr (*Undefined)();
};
typedef A_u_long PF_SampleEdgeBehav;
typedef unsigned short A_u_short;
struct PF_CompositeMode {
  PF_TransferMode xfer;
  A_long rand_seed;
  A_u_char opacity;
  PF_Boolean rgb_only;
  A_u_short opacitySu;
};
struct PF_SampPB {
  PF_Fixed x_radius;
  PF_Fixed y_radius;
  PF_Fixed area;
  PF_EffectWorld* src;
  PF_SampleEdgeBehav samp_behave;
  A_long allow_asynch;
  A_long motion_blur;
  PF_CompositeMode comp_mode;
  PF_PixelPtr mask0;
  A_u_char* fcm_table;
  A_u_char* fcd_table;
  A_long reserved[8];
};
struct PF_Point {
  A_long h;
  A_long v;
};
typedef A_long PF_MaskFlags;
struct PF_MaskWorld {
  PF_EffectWorld mask;
  PF_Point offset;
  PF_MaskFlags what_is_mask;
};
struct PF_FloatMatrix {
  PF_FpLong mat[3][3];
};
struct PF_Pixel16 {
  A_u_short alpha;
  A_u_short red;
  A_u_short green;
  A_u_short blue;
};
typedef A_long PF_OutFlags;
typedef A_long PF_OutFlags2;
struct PF_OutData {
  A_u_long my_version;
  A_char name[32];
  PF_Handle global_data;
  A_long num_params;
  PF_Handle sequence_data;
  A_long flat_sdata_size;
  PF_Handle frame_data;
  A_long width;
  A_long height;
  PF_Point origin;
  PF_OutFlags out_flags;
  A_char return_msg[256];
  A_long start_sampL;
  A_long dur_sampL;
  PF_SoundWorld dest_snd;
  PF_OutFlags2 out_flags2;
};
struct PF_PreRenderExtra {
  PF_PreRenderInput* input;
  PF_PreRenderOutput* output;
  PF_PreRenderCallbacks* cb;
};
typedef A_long PF_ChannelMask;
struct PF_RenderRequest {
  PF_LRect rect;
  PF_Field field;
  PF_ChannelMask channel_mask;
  PF_Boolean preserve_rgb_of_zero_alpha;
  char unused[3];
  A_long reserved[4];
};
typedef A_long PF_GPU_Framework;
struct PF_PreRenderInput {
  PF_RenderRequest output_request;
  short bitdepth;
  const void* gpu_data;
  PF_GPU_Framework what_gpu;
  A_u_long device_index;
};
typedef short PF_RenderOutputFlags;
typedef void (*PF_DeletePreRenderDataFunc)(void*);
struct PF_PreRenderOutput {
  PF_LRect result_rect;
  PF_LRect max_result_rect;
  PF_Boolean solid;
  PF_Boolean reserved;
  PF_RenderOutputFlags flags;
  void* pre_render_data;
  PF_DeletePreRenderDataFunc delete_pre_render_data_func;
};
struct PF_PreRenderCallbacks {
  PF_Err (*checkout_layer)(PF_ProgPtr, PF_ParamIndex, A_long, const PF_RenderRequest*, A_long, A_long, A_u_long, PF_CheckoutResult*);
  PF_Err (*GuidMixInPtr)(PF_ProgPtr, A_u_long, const void*);
};
struct PF_CheckoutResult {
  PF_LRect result_rect;
  PF_LRect max_result_rect;
  PF_RationalScale par;
  PF_Boolean solid;
  PF_Boolean reservedB[3];
  A_long ref_width;
  A_long ref_height;
  A_long reserved[6];
};
struct PF_SmartRenderExtra {
  PF_SmartRenderInput* input;
  PF_SmartRenderCallbacks* cb;
};
struct PF_SmartRenderInput {
  PF_RenderRequest output_request;
  short bitdepth;
  void* pre_render_data;
  const void* gpu_data;
  PF_GPU_Framework what_gpu;
  A_u_long device_index;
};
struct PF_SmartRenderCallbacks {
  PF_Err (*checkout_layer_pixels)(PF_ProgPtr, A_long, PF_EffectWorld**);
  PF_Err (*checkin_layer_pixels)(PF_ProgPtr, A_long);
  PF_Err (*checkout_output)(PF_ProgPtr, PF_EffectWorld**);
};
typedef A_long PF_FunctionSelector;
typedef A_long PF_ArbCompareResult;
typedef A_long PF_ArbPrintFlags;
struct PF_ArbParamsExtra {
  PF_FunctionSelector which_function;
  A_short id;
  A_short padding;
  union {
    struct {
      void* refconPV;
      PF_ArbitraryH* arbPH;
    } new_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH arbH;
    } dispose_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH src_arbH;
      PF_ArbitraryH* dst_arbPH;
    } copy_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH arbH;
      A_u_long* flat_data_sizePLu;
    } flat_size_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH arbH;
      A_u_long buf_sizeLu;
      void* flat_dataPV;
    } flatten_func_params;
    struct {
      void* refconPV;
      A_u_long buf_sizeLu;
      const void* flat_dataPV;
      PF_ArbitraryH* arbPH;
    } unflatten_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH left_arbH;
      PF_ArbitraryH right_arbH;
      PF_FpLong tF;
      PF_ArbitraryH* interpPH;
    } interp_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH a_arbH;
      PF_ArbitraryH b_arbH;
      PF_ArbCompareResult* compareP;
    } compare_func_params;
    struct {
      void* refconPV;
      PF_ArbitraryH arbH;
      A_u_long* print_sizePLu;
    } print_size_func_params;
    struct {
      void* refconPV;
      PF_ArbPrintFlags print_flags;
      PF_ArbitraryH arbH;
      A_u_long print_sizeLu;
      A_char* print_bufferPC;
    } print_func_params;
    struct {
      void* refconPV;
      const A_char* bufPC;
      A_u_long bytes_to_scanLu;
      PF_ArbitraryH* arbPH;
    } scan_func_params;
  } u;
};
struct PF_UserChangedParamExtra {
  PF_ParamIndex param_index;
};
typedef PF_Context** PF_ContextH;
typedef A_long PF_EventType;
typedef A_long PF_Modifiers;
typedef long long A_intptr_t;
struct PF_DoClickEventInfo {
  A_u_long when;
  PF_Point screen_point;
  A_long num_clicks;
  PF_Modifiers modifiers;
  A_intptr_t continue_refcon[4];
  PF_Boolean send_drag;
  PF_Boolean last_time;
};
struct PF_DrawEventInfo {
  PF_UnionableRect update_rect;
  A_long depth;
};
typedef A_u_long PF_KeyCode;
struct PF_KeyDownEvent {
  A_u_long when;
  PF_Point screen_point;
  PF_KeyCode keycode;
  PF_Modifiers modifiers;
};
typedef A_long PF_CursorType;
struct PF_AdjustCursorEventInfo {
  PF_Point screen_point;
  PF_Modifiers modifiers;
  PF_CursorType set_cursor;
};
union PF_EventUnion {
  PF_DoClickEventInfo do_click;
  PF_DrawEventInfo draw;
  PF_KeyDownEvent key_down;
  PF_AdjustCursorEventInfo adjust_cursor;
};
typedef A_long PF_EffectArea;
struct PF_EffectWindowInfo {
  PF_ParamIndex index;
  PF_EffectArea area;
  PF_UnionableRect current_frame;
  PF_UnionableRect param_title_frame;
  A_long horiz_offset;
};
struct PF_EventCallbacks {
  void* refcon;
  PF_Err (*layer_to_comp)(void*, PF_ContextH, A_long, A_long, PF_FixedPoint*);
  PF_Err (*comp_to_layer)(void*, PF_ContextH, A_long, A_long, PF_FixedPoint*);
  PF_Err (*get_comp2layer_xform)(void*, PF_ContextH, A_long, A_long, A_long*, PF_FloatMatrix*);
  PF_Err (*get_layer2comp_xform)(void*, PF_ContextH, A_long, A_long, PF_FloatMatrix*);
  PF_Err (*source_to_frame)(void*, PF_ContextH, PF_FixedPoint*);
  PF_Err (*frame_to_source)(void*, PF_ContextH, PF_FixedPoint*);
  PF_Err (*info_draw_color)(void*, PF_Pixel);
  PF_Err (*info_draw_text)(void*, const A_char*, const A_char*);
};
typedef A_long PF_EventInFlags;
typedef A_long PF_EventOutFlags;
struct PF_EventExtra {
  PF_ContextH contextH;
  PF_EventType e_type;
  PF_EventUnion u;
  PF_EffectWindowInfo effect_win;
  PF_EventCallbacks cbs;
  PF_EventInFlags evt_in_flags;
  PF_EventOutFlags evt_out_flags;
};
typedef A_long PF_WindowType;
typedef _PF_ContextRefcon* PF_ContextRefcon;
typedef _DRAWBOT_DrawRef* DRAWBOT_DrawRef;
struct PF_Context {
  A_u_long magic;
  PF_WindowType w_type;
  PF_ContextRefcon reserved_flt;
  A_intptr_t plugin_state[4];
  DRAWBOT_DrawRef reserved_drawref;
  void* reserved_paneP;
  void* reserved_job_manageP;
};
struct PF_FixedPoint {
  PF_Fixed x;
  PF_Fixed y;
};
struct PF_GPUDeviceSetupExtra {
  PF_GPUDeviceSetupInput* input;
  PF_GPUDeviceSetupOutput* output;
};
struct PF_GPUDeviceSetupInput {
  PF_GPU_Framework what_gpu;
  A_u_long device_index;
};
struct PF_GPUDeviceSetupOutput {
  void* gpu_data;
};
struct PF_GPUDeviceSetdownExtra {
  PF_GPUDeviceSetdownInput* input;
};
struct PF_GPUDeviceSetdownInput {
  void* gpu_data;
  PF_GPU_Framework what_gpu;
  A_u_long device_index;
};
struct PF_PixelFloat {
  PF_FpShort alpha;
  PF_FpShort red;
  PF_FpShort green;
  PF_FpShort blue;
};
typedef _AEGP_GlobalRefcon* AEGP_GlobalRefcon;
struct PF_AdvAppSuite1 {
  PF_Err (*PF_SetProjectDirty)();
  PF_Err (*PF_SaveProject)();
  PF_Err (*PF_SaveBackgroundState)();
  PF_Err (*PF_ForceForeground)();
  PF_Err (*PF_RestoreBackgroundState)();
  PF_Err (*PF_RefreshAllWindows)();
  PF_Err (*PF_InfoDrawText)(const A_char*, const A_char*);
  PF_Err (*PF_InfoDrawColor)(PF_Pixel);
  PF_Err (*PF_InfoDrawText3)(const A_char*, const A_char*, const A_char*);
  PF_Err (*PF_InfoDrawText3Plus)(const A_char*, const A_char*, const A_char*, const A_char*, const A_char*);
};
struct PF_AdvAppSuite2 {
  PF_Err (*PF_SetProjectDirty)();
  PF_Err (*PF_SaveProject)();
  PF_Err (*PF_SaveBackgroundState)();
  PF_Err (*PF_ForceForeground)();
  PF_Err (*PF_RestoreBackgroundState)();
  PF_Err (*PF_RefreshAllWindows)();
  PF_Err (*PF_InfoDrawText)(const A_char*, const A_char*);
  PF_Err (*PF_InfoDrawColor)(PF_Pixel);
  PF_Err (*PF_InfoDrawText3)(const A_char*, const A_char*, const A_char*);
  PF_Err (*PF_InfoDrawText3Plus)(const A_char*, const A_char*, const A_char*, const A_char*, const A_char*);
  PF_Err (*PF_AppendInfoText)(const A_char*);
};
typedef unsigned char A_Boolean;
struct PF_AdvTimeSuite4 {
  PF_Err (*PF_FormatTimeActiveItem)(A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTime)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTimePlus)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, PF_Boolean, A_char*);
  PF_Err (*PF_GetTimeDisplayPref)(PF_TimeDisplayPrefVersion3*, A_long*);
  PF_Err (*PF_TimeCountFrames)(const A_Time*, const A_Time*, A_Boolean, A_long*);
};
struct PF_TimeDisplayPrefVersion3 {
  A_char display_mode;
  A_long framemax;
  A_long frames_per_foot;
  A_char frames_start;
  A_Boolean nondrop30B;
  A_Boolean honor_source_timecodeB;
  A_Boolean use_feet_framesB;
};
struct A_Time {
  A_long value;
  A_u_long scale;
};
struct PF_AdvTimeSuite3 {
  PF_Err (*PF_FormatTimeActiveItem)(A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTime)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTimePlus)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, PF_Boolean, A_char*);
  PF_Err (*PF_GetTimeDisplayPref)(PF_TimeDisplayPrefVersion3*, A_long*);
};
struct PF_AdvTimeSuite2 {
  PF_Err (*PF_FormatTimeActiveItem)(A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTime)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTimePlus)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, PF_Boolean, A_char*);
  PF_Err (*PF_GetTimeDisplayPref)(PF_TimeDisplayPrefVersion2*, A_long*);
};
struct PF_TimeDisplayPrefVersion2 {
  A_char display_mode;
  A_char framemax;
  A_char frames_per_foot;
  A_char frames_start;
  A_Boolean nondrop30B;
  A_Boolean honor_source_timecodeB;
  A_Boolean use_feet_framesB;
};
struct PF_AdvTimeSuite1 {
  PF_Err (*PF_FormatTimeActiveItem)(A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTime)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, A_char*);
  PF_Err (*PF_FormatTimePlus)(PF_InData*, PF_EffectWorld*, A_long, A_u_long, PF_Boolean, PF_Boolean, A_char*);
  PF_Err (*PF_GetTimeDisplayPref)(PF_TimeDisplayPref*, A_long*);
};
struct PF_TimeDisplayPref {
  A_char time_display_format;
  A_char framemax;
  A_char nondrop30;
  A_char frames_per_foot;
};
typedef A_long A_LegacyEnumType;
typedef A_LegacyEnumType PF_Step;
struct PF_AdvItemSuite1 {
  PF_Err (*PF_MoveTimeStep)(PF_InData*, PF_EffectWorld*, PF_Step, A_long);
  PF_Err (*PF_MoveTimeStepActiveItem)(PF_Step, A_long);
  PF_Err (*PF_TouchActiveItem)();
  PF_Err (*PF_ForceRerender)(PF_InData*, PF_EffectWorld*);
  PF_Err (*PF_EffectIsActiveOrEnabled)(PF_ContextH, PF_Boolean*);
};
typedef A_long PF_ChannelIndex;
typedef A_long PF_ChannelType;
typedef PF_ChannelRef* PF_ChannelRefPtr;
typedef A_long PF_DataType;
struct PF_ChannelSuite1 {
  PF_Err (*PF_GetLayerChannelCount)(PF_ProgPtr, PF_ParamIndex, A_long*);
  PF_Err (*PF_GetLayerChannelIndexedRefAndDesc)(PF_ProgPtr, PF_ParamIndex, PF_ChannelIndex, PF_Boolean*, PF_ChannelRef*, PF_ChannelDesc*);
  PF_Err (*PF_GetLayerChannelTypedRefAndDesc)(PF_ProgPtr, PF_ParamIndex, PF_ChannelType, PF_Boolean*, PF_ChannelRef*, PF_ChannelDesc*);
  PF_Err (*PF_CheckoutLayerChannel)(PF_ProgPtr, PF_ChannelRefPtr, A_long, A_long, A_u_long, PF_DataType, PF_ChannelChunk*);
  PF_Err (*PF_CheckinLayerChannel)(PF_ProgPtr, PF_ChannelRefPtr, PF_ChannelChunk*);
};
struct PF_ChannelRef {
  A_intptr_t opaque[8];
};
struct PF_ChannelDesc {
  PF_ChannelType channel_type;
  A_char name[64];
  PF_DataType data_type;
  A_long dimension;
};
struct PF_ChannelChunk {
  PF_ChannelRef channel_ref;
  A_long widthL;
  A_long heightL;
  A_long dimensionL;
  A_long row_bytesL;
  PF_DataType data_type;
  PF_Handle dataH;
  void* dataPV;
};
typedef A_u_longlong A_HandleSize;
struct PF_HandleSuite1 {
  PF_Handle (*host_new_handle)(A_HandleSize);
  void* (*host_lock_handle)(PF_Handle);
  void (*host_unlock_handle)(PF_Handle);
  void (*host_dispose_handle)(PF_Handle);
  A_HandleSize (*host_get_handle_size)(PF_Handle);
  PF_Err (*host_resize_handle)(A_HandleSize, PF_Handle*);
};
struct PF_ANSICallbacksSuite1 {
  A_FpLong (*atan)(A_FpLong);
  A_FpLong (*atan2)(A_FpLong, A_FpLong);
  A_FpLong (*ceil)(A_FpLong);
  A_FpLong (*cos)(A_FpLong);
  A_FpLong (*exp)(A_FpLong);
  A_FpLong (*fabs)(A_FpLong);
  A_FpLong (*floor)(A_FpLong);
  A_FpLong (*fmod)(A_FpLong, A_FpLong);
  A_FpLong (*hypot)(A_FpLong, A_FpLong);
  A_FpLong (*log)(A_FpLong);
  A_FpLong (*log10)(A_FpLong);
  A_FpLong (*pow)(A_FpLong, A_FpLong);
  A_FpLong (*sin)(A_FpLong);
  A_FpLong (*sqrt)(A_FpLong);
  A_FpLong (*tan)(A_FpLong);
  int (*sprintf)(A_char*, const A_char*, ...);
  A_char* (*strcpy)(A_char*, const A_char*);
  A_FpLong (*asin)(A_FpLong);
  A_FpLong (*acos)(A_FpLong);
};
struct PF_PixelDataSuite1 {
  PF_Err (*get_pixel_data8)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel8**);
  PF_Err (*get_pixel_data16)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel16**);
  PF_Err (*get_pixel_data_float)(PF_EffectWorld*, PF_PixelPtr, PF_PixelFloat**);
};
struct PF_PixelDataSuite2 {
  PF_Err (*get_pixel_data8)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel8**);
  PF_Err (*get_pixel_data16)(PF_EffectWorld*, PF_PixelPtr, PF_Pixel16**);
  PF_Err (*get_pixel_data_float)(PF_EffectWorld*, PF_PixelPtr, PF_PixelFloat**);
  PF_Err (*get_pixel_data_float_gpu)(PF_EffectWorld*, void**);
};
struct PF_ColorCallbacksSuite1 {
  PF_Err (*RGBtoHLS)(PF_ProgPtr, PF_Pixel*, PF_Fixed*);
  PF_Err (*HLStoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel*);
  PF_Err (*RGBtoYIQ)(PF_ProgPtr, PF_Pixel*, PF_Fixed*);
  PF_Err (*YIQtoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel*);
  PF_Err (*Luminance)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Hue)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Lightness)(PF_ProgPtr, PF_Pixel*, A_long*);
  PF_Err (*Saturation)(PF_ProgPtr, PF_Pixel*, A_long*);
};
struct PF_ColorCallbacks16Suite1 {
  PF_Err (*RGBtoHLS)(PF_ProgPtr, PF_Pixel16*, PF_Fixed*);
  PF_Err (*HLStoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel16*);
  PF_Err (*RGBtoYIQ)(PF_ProgPtr, PF_Pixel16*, PF_Fixed*);
  PF_Err (*YIQtoRGB)(PF_ProgPtr, PF_Fixed*, PF_Pixel16*);
  PF_Err (*Luminance)(PF_ProgPtr, PF_Pixel16*, A_long*);
  PF_Err (*Hue)(PF_ProgPtr, PF_Pixel16*, A_long*);
  PF_Err (*Lightness)(PF_ProgPtr, PF_Pixel16*, A_long*);
  PF_Err (*Saturation)(PF_ProgPtr, PF_Pixel16*, A_long*);
};
struct PF_ColorCallbacksFloatSuite1 {
  PF_Err (*RGBtoHLS)(PF_ProgPtr, PF_PixelFloat*, PF_Fixed*);
  PF_Err (*HLStoRGB)(PF_ProgPtr, PF_Fixed*, PF_PixelFloat*);
  PF_Err (*RGBtoYIQ)(PF_ProgPtr, PF_PixelFloat*, PF_Fixed*);
  PF_Err (*YIQtoRGB)(PF_ProgPtr, PF_Fixed*, PF_PixelFloat*);
  PF_Err (*Luminance)(PF_ProgPtr, PF_PixelFloat*, float*);
  PF_Err (*Hue)(PF_ProgPtr, PF_PixelFloat*, float*);
  PF_Err (*Lightness)(PF_ProgPtr, PF_PixelFloat*, float*);
  PF_Err (*Saturation)(PF_ProgPtr, PF_PixelFloat*, float*);
};
typedef void* PF_BatchSampleFunc;
typedef void* PF_BatchSample16Func;
struct PF_BatchSamplingSuite1 {
  PF_Err (*begin_sampling)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_SampPB*);
  PF_Err (*end_sampling)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_SampPB*);
  PF_Err (*get_batch_func)(PF_ProgPtr, PF_Quality, PF_ModeFlags, const PF_SampPB*, PF_BatchSampleFunc*);
  PF_Err (*get_batch_func16)(PF_ProgPtr, PF_Quality, PF_ModeFlags, const PF_SampPB*, PF_BatchSample16Func*);
};
struct PF_Sampling8Suite1 {
  PF_Err (*nn_sample)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel*);
  PF_Err (*subpixel_sample)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel*);
  PF_Err (*area_sample)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel*);
};
struct PF_Sampling16Suite1 {
  PF_Err (*nn_sample16)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel16*);
  PF_Err (*subpixel_sample16)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel16*);
  PF_Err (*area_sample16)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_Pixel16*);
};
struct PF_SamplingFloatSuite1 {
  PF_Err (*nn_sample_float)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_PixelFloat*);
  PF_Err (*subpixel_sample_float)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_PixelFloat*);
  PF_Err (*area_sample_float)(PF_ProgPtr, PF_Fixed, PF_Fixed, const PF_SampPB*, PF_PixelFloat*);
};
typedef A_long PF_PixelFormat;
struct PF_WorldSuite2 {
  PF_Err (*PF_NewWorld)(PF_ProgPtr, A_long, A_long, PF_Boolean, PF_PixelFormat, PF_EffectWorld*);
  PF_Err (*PF_DisposeWorld)(PF_ProgPtr, PF_EffectWorld*);
  PF_Err (*PF_GetPixelFormat)(const PF_EffectWorld*, PF_PixelFormat*);
};
struct PF_WorldSuite1 {
  PF_Err (*new_world)(PF_ProgPtr, A_long, A_long, PF_NewWorldFlags, PF_EffectWorld*);
  PF_Err (*dispose_world)(PF_ProgPtr, PF_EffectWorld*);
};
struct PF_Iterate8Suite1 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_lut)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, A_u_char*, A_u_char*, A_u_char*, A_u_char*, PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_generic)(A_long, void*, PF_Err (*)(void*, A_long, A_long, A_long));
};
struct PF_Iterate8Suite2 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_lut)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, A_u_char*, A_u_char*, A_u_char*, A_u_char*, PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel*, PF_Pixel*), PF_EffectWorld*);
  PF_Err (*iterate_generic)(A_long, void*, PF_Err (*)(void*, A_long, A_long, A_long));
};
struct PF_iterate16Suite1 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
};
struct PF_iterate16Suite2 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_Err (*)(void*, A_long, A_long, PF_Pixel16*, PF_Pixel16*), PF_EffectWorld*);
};
typedef PF_Err (*PF_IteratePixelFloatFunc)(void*, A_long, A_long, PF_PixelFloat*, PF_PixelFloat*);
struct PF_iterateFloatSuite1 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
};
struct PF_iterateFloatSuite2 {
  PF_Err (*iterate)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
  PF_Err (*iterate_origin)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
  PF_Err (*iterate_origin_non_clip_src)(PF_InData*, A_long, A_long, PF_EffectWorld*, const PF_Rect*, const PF_Point*, void*, PF_IteratePixelFloatFunc, PF_EffectWorld*);
};
struct PF_WorldTransformSuite1 {
  PF_Err (*composite_rect)(PF_ProgPtr, PF_Rect*, A_long, PF_EffectWorld*, A_long, A_long, PF_Field, PF_XferMode, PF_EffectWorld*);
  PF_Err (*blend)(PF_ProgPtr, const PF_EffectWorld*, const PF_EffectWorld*, PF_Fixed, PF_EffectWorld*);
  PF_Err (*convolve)(PF_ProgPtr, PF_EffectWorld*, const PF_Rect*, PF_KernelFlags, A_long, void*, void*, void*, void*, PF_EffectWorld*);
  PF_Err (*copy)(PF_ProgPtr, PF_EffectWorld*, PF_EffectWorld*, PF_Rect*, PF_Rect*);
  PF_Err (*copy_hq)(PF_ProgPtr, PF_EffectWorld*, PF_EffectWorld*, PF_Rect*, PF_Rect*);
  PF_Err (*transfer_rect)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_Field, const PF_Rect*, const PF_EffectWorld*, const PF_CompositeMode*, const PF_MaskWorld*, A_long, A_long, PF_EffectWorld*);
  PF_Err (*transform_world)(PF_ProgPtr, PF_Quality, PF_ModeFlags, PF_Field, const PF_EffectWorld*, const PF_CompositeMode*, const PF_MaskWorld*, const PF_FloatMatrix*, A_long, PF_Boolean, const PF_Rect*, PF_EffectWorld*);
};
struct PF_FillMatteSuite2 {
  PF_Err (*fill)(PF_ProgPtr, const PF_Pixel*, const PF_Rect*, PF_EffectWorld*);
  PF_Err (*fill16)(PF_ProgPtr, const PF_Pixel16*, const PF_Rect*, PF_EffectWorld*);
  PF_Err (*fill_float)(PF_ProgPtr, const PF_PixelFloat*, const PF_Rect*, PF_EffectWorld*);
  PF_Err (*premultiply)(PF_ProgPtr, A_long, PF_EffectWorld*);
  PF_Err (*premultiply_color)(PF_ProgPtr, PF_EffectWorld*, const PF_Pixel*, A_long, PF_EffectWorld*);
  PF_Err (*premultiply_color16)(PF_ProgPtr, PF_EffectWorld*, const PF_Pixel16*, A_long, PF_EffectWorld*);
  PF_Err (*premultiply_color_float)(PF_ProgPtr, PF_EffectWorld*, const PF_PixelFloat*, A_long, PF_EffectWorld*);
};
struct PF_GPUDeviceSuite1 {
  PF_Err (*GetDeviceCount)(PF_ProgPtr, A_u_long*);
  PF_Err (*GetDeviceInfo)(PF_ProgPtr, A_u_long, PF_GPUDeviceInfo*);
  PF_Err (*AcquireExclusiveDeviceAccess)(PF_ProgPtr, A_u_long);
  PF_Err (*ReleaseExclusiveDeviceAccess)(PF_ProgPtr, A_u_long);
  PF_Err (*AllocateDeviceMemory)(PF_ProgPtr, A_u_long, size_t, void**);
  PF_Err (*FreeDeviceMemory)(PF_ProgPtr, A_u_long, void*);
  PF_Err (*PurgeDeviceMemory)(PF_ProgPtr, A_u_long, size_t, size_t*);
  PF_Err (*AllocateHostMemory)(PF_ProgPtr, A_u_long, size_t, void**);
  PF_Err (*FreeHostMemory)(PF_ProgPtr, A_u_long, void*);
  PF_Err (*PurgeHostMemory)(PF_ProgPtr, A_u_long, size_t, size_t*);
  PF_Err (*CreateGPUWorld)(PF_ProgPtr, A_u_long, A_long, A_long, PF_RationalScale, PF_Field, PF_PixelFormat, PF_Boolean, PF_EffectWorld**);
  PF_Err (*DisposeGPUWorld)(PF_ProgPtr, PF_EffectWorld*);
  PF_Err (*GetGPUWorldData)(PF_ProgPtr, PF_EffectWorld*, void**);
  PF_Err (*GetGPUWorldSize)(PF_ProgPtr, PF_EffectWorld*, size_t*);
  PF_Err (*GetGPUWorldDeviceIndex)(PF_ProgPtr, PF_EffectWorld*, A_u_long*);
};
struct PF_GPUDeviceInfo {
  PF_GPU_Framework device_framework;
  PF_Boolean compatibleB;
  void* platformPV;
  void* devicePV;
  void* contextPV;
  void* command_queuePV;
  void* offscreen_opengl_contextPV;
  void* offscreen_opengl_devicePV;
};
typedef PF_PathOutline* PF_PathOutlinePtr;
struct PF_PathQuerySuite1 {
  PF_Err (*PF_NumPaths)(PF_ProgPtr, A_long*);
  PF_Err (*PF_PathInfo)(PF_ProgPtr, A_long, PF_PathID*);
  PF_Err (*PF_CheckoutPath)(PF_ProgPtr, PF_PathID, A_long, A_long, A_u_long, PF_PathOutlinePtr*);
  PF_Err (*PF_CheckinPath)(PF_ProgPtr, PF_PathID, PF_Boolean, PF_PathOutlinePtr);
};
typedef PF_PathSegPrep* PF_PathSegPrepPtr;
typedef A_long PF_MaskMode;
struct PF_PathDataSuite1 {
  PF_Err (*PF_PathIsOpen)(PF_ProgPtr, PF_PathOutlinePtr, PF_Boolean*);
  PF_Err (*PF_PathNumSegments)(PF_ProgPtr, PF_PathOutlinePtr, A_long*);
  PF_Err (*PF_PathVertexInfo)(PF_ProgPtr, PF_PathOutlinePtr, A_long, PF_PathVertex*);
  PF_Err (*PF_PathPrepareSegLength)(PF_ProgPtr, PF_PathOutlinePtr, A_long, A_long, PF_PathSegPrepPtr*);
  PF_Err (*PF_PathGetSegLength)(PF_ProgPtr, PF_PathOutlinePtr, A_long, PF_PathSegPrepPtr*, PF_FpLong*);
  PF_Err (*PF_PathEvalSegLength)(PF_ProgPtr, PF_PathOutlinePtr, PF_PathSegPrepPtr*, A_long, PF_FpLong, PF_FpLong*, PF_FpLong*);
  PF_Err (*PF_PathEvalSegLengthDeriv1)(PF_ProgPtr, PF_PathOutlinePtr, PF_PathSegPrepPtr*, A_long, PF_FpLong, PF_FpLong*, PF_FpLong*, PF_FpLong*, PF_FpLong*);
  PF_Err (*PF_PathCleanupSegLength)(PF_ProgPtr, PF_PathOutlinePtr, A_long, PF_PathSegPrepPtr*);
  PF_Err (*PF_PathIsInverted)(PF_ProgPtr, PF_PathID, PF_Boolean*);
  PF_Err (*PF_PathGetMaskMode)(PF_ProgPtr, PF_PathID, PF_MaskMode*);
  PF_Err (*PF_PathGetName)(PF_ProgPtr, PF_PathID, A_char*);
};
struct PF_PathVertex {
  PF_FpLong x;
  PF_FpLong y;
  PF_FpLong tan_in_x;
  PF_FpLong tan_in_y;
  PF_FpLong tan_out_x;
  PF_FpLong tan_out_y;
};
typedef A_long PF_TimeDir;
typedef A_long PF_KeyIndex;
struct PF_ParamUtilsSuite3 {
  PF_Err (*PF_UpdateParamUI)(PF_ProgPtr, PF_ParamIndex, const PF_ParamDef*);
  PF_Err (*PF_GetCurrentState)(PF_ProgPtr, PF_ParamIndex, const A_Time*, const A_Time*, PF_State*);
  PF_Err (*PF_AreStatesIdentical)(PF_ProgPtr, const PF_State*, const PF_State*, A_Boolean*);
  PF_Err (*PF_IsIdenticalCheckout)(PF_ProgPtr, PF_ParamIndex, A_long, A_long, A_u_long, A_long, A_long, A_u_long, PF_Boolean*);
  PF_Err (*PF_FindKeyframeTime)(PF_ProgPtr, PF_ParamIndex, A_long, A_u_long, PF_TimeDir, PF_Boolean*, PF_KeyIndex*, A_long*, A_u_long*);
  PF_Err (*PF_GetKeyframeCount)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex*);
  PF_Err (*PF_CheckoutKeyframe)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex, A_long*, A_u_long*, PF_ParamDef*);
  PF_Err (*PF_CheckinKeyframe)(PF_ProgPtr, PF_ParamDef*);
  PF_Err (*PF_KeyIndexToTime)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex, A_long*, A_u_long*);
};
struct PF_State {
  A_long reservedAL[4];
};
struct PF_ParamUtilsSuite1 {
  PF_Err (*PF_UpdateParamUI)(PF_ProgPtr, PF_ParamIndex, const PF_ParamDef*);
  PF_Err (*PF_GetCurrentStateObsolete)(PF_ProgPtr, PF_State*);
  PF_Err (*PF_HasParamChangedObsolete)(PF_ProgPtr, const PF_State*, PF_ParamIndex, PF_Boolean*);
  PF_Err (*PF_HaveInputsChangedOverTimeSpanObsolete)(PF_ProgPtr, const PF_State*, const A_Time*, const A_Time*, PF_Boolean*);
  PF_Err (*PF_IsIdenticalCheckout)(PF_ProgPtr, PF_ParamIndex, A_long, A_long, A_u_long, A_long, A_long, A_u_long, PF_Boolean*);
  PF_Err (*PF_FindKeyframeTime)(PF_ProgPtr, PF_ParamIndex, A_long, A_u_long, PF_TimeDir, PF_Boolean*, PF_KeyIndex*, A_long*, A_u_long*);
  PF_Err (*PF_GetKeyframeCount)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex*);
  PF_Err (*PF_CheckoutKeyframe)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex, A_long*, A_u_long*, PF_ParamDef*);
  PF_Err (*PF_CheckinKeyframe)(PF_ProgPtr, PF_ParamDef*);
  PF_Err (*PF_KeyIndexToTime)(PF_ProgPtr, PF_ParamIndex, PF_KeyIndex, A_long*, A_u_long*);
};
struct PF_ColorParamSuite1 {
  PF_Err (*PF_GetFloatingPointColorFromColorDef)(PF_ProgPtr, const PF_ParamDef*, PF_PixelFloat*);
};
struct PF_PointParamSuite1 {
  PF_Err (*PF_GetFloatingPointValueFromPointDef)(PF_ProgPtr, const PF_ParamDef*, A_FloatPoint*);
};
struct A_FloatPoint {
  A_FpLong x;
  A_FpLong y;
};
struct PF_AngleParamSuite1 {
  PF_Err (*PF_GetFloatingPointValueFromAngleDef)(PF_ProgPtr, const PF_ParamDef*, A_FpLong*);
};
typedef A_short PF_App_ColorType;
typedef A_LegacyEnumType PF_FontStyleSheet;
typedef A_short PF_EyeDropperSampleMode;
typedef A_u_short A_UTF16Char;
typedef _PF_AppProgressDialog* PF_AppProgressDialogP;
struct PFAppSuite6 {
  PF_Err (*PF_AppGetBgColor)(PF_App_Color*);
  PF_Err (*PF_AppGetColor)(PF_App_ColorType, PF_App_Color*);
  PF_Err (*PF_AppGetLanguage)(A_char*);
  PF_Err (*PF_GetPersonalInfo)(PF_AppPersonalTextInfo*);
  PF_Err (*PF_GetFontStyleSheet)(PF_FontStyleSheet, PF_FontName*, A_short*, A_short*, A_short*);
  PF_Err (*PF_SetCursor)(PF_CursorType);
  PF_Err (*PF_IsRenderEngine)(PF_Boolean*);
  PF_Err (*PF_AppColorPickerDialog)(const A_char*, const PF_PixelFloat*, PF_Boolean, PF_PixelFloat*);
  PF_Err (*PF_GetMouse)(PF_Point*);
  PF_Err (*PF_InvalidateRect)(PF_ContextH, const PF_Rect*);
  PF_Err (*PF_ConvertLocalToGlobal)(const PF_Point*, PF_Point*);
  PF_Err (*PF_GetColorAtGlobalPoint)(const PF_Point*, A_short, PF_EyeDropperSampleMode, PF_PixelFloat*);
  PF_Err (*PF_CreateNewAppProgressDialog)(const A_UTF16Char*, const A_UTF16Char*, PF_Boolean, PF_AppProgressDialogP*);
  PF_Err (*PF_AppProgressDialogUpdate)(PF_AppProgressDialogP, A_long, A_long);
  PF_Err (*PF_DisposeAppProgressDialog)(PF_AppProgressDialogP);
};
struct PF_App_Color {
  A_u_short red;
  A_u_short green;
  A_u_short blue;
};
struct PF_AppPersonalTextInfo {
  A_char name[64];
  A_char org[64];
  A_char serial_str[64];
};
struct PF_FontName {
  A_char font_nameAC[256];
};
struct PFAppSuite4 {
  PF_Err (*PF_AppGetBgColor)(PF_App_Color*);
  PF_Err (*PF_AppGetColor)(PF_App_ColorType, PF_App_Color*);
  PF_Err (*PF_GetPersonalInfo)(PF_AppPersonalTextInfo*);
  PF_Err (*PF_GetFontStyleSheet)(PF_FontStyleSheet, PF_FontName*, A_short*, A_short*, A_short*);
  PF_Err (*PF_SetCursor)(PF_CursorType);
  PF_Err (*PF_IsRenderEngine)(PF_Boolean*);
  PF_Err (*PF_AppColorPickerDialog)(const A_char*, const PF_PixelFloat*, PF_Boolean, PF_PixelFloat*);
  PF_Err (*PF_GetMouse)(PF_Point*);
  PF_Err (*PF_InvalidateRect)(PF_ContextH, const PF_Rect*);
  PF_Err (*PF_ConvertLocalToGlobal)(const PF_Point*, PF_Point*);
  PF_Err (*PF_GetColorAtGlobalPoint)(const PF_Point*, A_short, PF_EyeDropperSampleMode, PF_PixelFloat*);
};
struct PFAppSuite5 {
  PF_Err (*PF_AppGetBgColor)(PF_App_Color*);
  PF_Err (*PF_AppGetColor)(PF_App_ColorType, PF_App_Color*);
  PF_Err (*PF_AppGetLanguage)(A_char*);
  PF_Err (*PF_GetPersonalInfo)(PF_AppPersonalTextInfo*);
  PF_Err (*PF_GetFontStyleSheet)(PF_FontStyleSheet, PF_FontName*, A_short*, A_short*, A_short*);
  PF_Err (*PF_SetCursor)(PF_CursorType);
  PF_Err (*PF_IsRenderEngine)(PF_Boolean*);
  PF_Err (*PF_AppColorPickerDialog)(const A_char*, const PF_PixelFloat*, PF_Boolean, PF_PixelFloat*);
  PF_Err (*PF_GetMouse)(PF_Point*);
  PF_Err (*PF_InvalidateRect)(PF_ContextH, const PF_Rect*);
  PF_Err (*PF_ConvertLocalToGlobal)(const PF_Point*, PF_Point*);
  PF_Err (*PF_GetColorAtGlobalPoint)(const PF_Point*, A_short, PF_EyeDropperSampleMode, PF_PixelFloat*);
};
struct PF_EffectUISuite1 {
  PF_Err (*PF_SetOptionsButtonName)(PF_ProgPtr, const A_char*);
};
typedef _PF_AsyncManager* PF_AsyncManagerP;
struct PF_EffectCustomUISuite2 {
  PF_Err (*PF_GetDrawingReference)(PF_ContextH, DRAWBOT_DrawRef*);
  PF_Err (*PF_GetContextAsyncManager)(PF_InData*, PF_EventExtra*, PF_AsyncManagerP*);
};
struct PF_EffectCustomUISuite1 {
  PF_Err (*PF_GetDrawingReference)(PF_ContextH, DRAWBOT_DrawRef*);
};
typedef A_LegacyEnumType PF_SuiteTool;
struct PF_HelperSuite1 {
  PF_Err (*PF_GetCurrentTool)(PF_SuiteTool*);
};
typedef A_LegacyEnumType PF_ExtendedSuiteTool;
struct PF_HelperSuite2 {
  PF_Err (*PF_ParseClipboard)();
  PF_Err (*PF_SetCurrentExtendedTool)(PF_ExtendedSuiteTool);
  PF_Err (*PF_GetCurrentExtendedTool)(PF_ExtendedSuiteTool*);
};
typedef A_long A_Err;
typedef _AEGP_Project** AEGP_ProjectH;
typedef _Up_OpaqueMem** AEGP_MemHandle;
typedef _AEGP_Item** AEGP_ItemH;
typedef A_char AEGP_ProjBitDepth;
struct AEGP_ProjSuite6 {
  A_Err (*AEGP_GetNumProjects)(A_long*);
  A_Err (*AEGP_GetProjectByIndex)(A_long, AEGP_ProjectH*);
  A_Err (*AEGP_GetProjectName)(AEGP_ProjectH, A_char*);
  A_Err (*AEGP_GetProjectPath)(AEGP_ProjectH, AEGP_MemHandle*);
  A_Err (*AEGP_GetProjectRootFolder)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_SaveProjectToPath)(AEGP_ProjectH, const A_UTF16Char*);
  A_Err (*AEGP_GetProjectTimeDisplay)(AEGP_ProjectH, AEGP_TimeDisplay3*);
  A_Err (*AEGP_SetProjectTimeDisplay)(AEGP_ProjectH, const AEGP_TimeDisplay3*);
  A_Err (*AEGP_ProjectIsDirty)(AEGP_ProjectH, A_Boolean*);
  A_Err (*AEGP_SaveProjectAs)(AEGP_ProjectH, const A_UTF16Char*);
  A_Err (*AEGP_NewProject)(AEGP_ProjectH*);
  A_Err (*AEGP_OpenProjectFromPath)(const A_UTF16Char*, AEGP_ProjectH*);
  A_Err (*AEGP_GetProjectBitDepth)(AEGP_ProjectH, AEGP_ProjBitDepth*);
  A_Err (*AEGP_SetProjectBitDepth)(AEGP_ProjectH, AEGP_ProjBitDepth);
};
typedef char AEGP_TimeDisplayMode;
typedef char AEGP_SourceTimecodeDisplayMode;
typedef char AEGP_FramesDisplayMode;
struct AEGP_TimeDisplay3 {
  AEGP_TimeDisplayMode display_mode;
  AEGP_SourceTimecodeDisplayMode footage_display_mode;
  A_Boolean display_dropframeB;
  A_Boolean use_feet_framesB;
  A_char timebaseC;
  A_char frames_per_footC;
  AEGP_FramesDisplayMode frames_display_mode;
};
struct AEGP_ProjSuite5 {
  A_Err (*AEGP_GetNumProjects)(A_long*);
  A_Err (*AEGP_GetProjectByIndex)(A_long, AEGP_ProjectH*);
  A_Err (*AEGP_GetProjectName)(AEGP_ProjectH, A_char*);
  A_Err (*AEGP_GetProjectPath)(AEGP_ProjectH, AEGP_MemHandle*);
  A_Err (*AEGP_GetProjectRootFolder)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_SaveProjectToPath)(AEGP_ProjectH, const A_UTF16Char*);
  A_Err (*AEGP_GetProjectTimeDisplay)(AEGP_ProjectH, AEGP_TimeDisplay2*);
  A_Err (*AEGP_SetProjectTimeDisplay)(AEGP_ProjectH, const AEGP_TimeDisplay2*);
  A_Err (*AEGP_ProjectIsDirty)(AEGP_ProjectH, A_Boolean*);
  A_Err (*AEGP_SaveProjectAs)(AEGP_ProjectH, const A_UTF16Char*);
  A_Err (*AEGP_NewProject)(AEGP_ProjectH*);
  A_Err (*AEGP_OpenProjectFromPath)(const A_UTF16Char*, AEGP_ProjectH*);
  A_Err (*AEGP_GetProjectBitDepth)(AEGP_ProjectH, AEGP_ProjBitDepth*);
  A_Err (*AEGP_SetProjectBitDepth)(AEGP_ProjectH, AEGP_ProjBitDepth);
};
typedef A_char AEGP_TimeDisplayType;
struct AEGP_TimeDisplay2 {
  AEGP_TimeDisplayType time_display_type;
  A_char timebaseC;
  A_Boolean non_drop_30B;
  A_char frames_per_footC;
  A_long starting_frameL;
  A_Boolean auto_timecode_baseB;
};
typedef A_short AEGP_ItemType;
typedef A_long AEGP_PluginID;
typedef A_long AEGP_ItemFlags;
typedef A_char AEGP_LabelID;
typedef _AEGP_ItemView* AEGP_ItemViewP;
struct AEGP_ItemSuite9 {
  A_Err (*AEGP_GetFirstProjItem)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_GetNextProjItem)(AEGP_ProjectH, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_PluginID, AEGP_ItemH, AEGP_MemHandle*);
  A_Err (*AEGP_SetItemName)(AEGP_ItemH, const A_UTF16Char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemParentFolder)(AEGP_ItemH, AEGP_ItemH);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_UTF16Char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, AEGP_MemHandle*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const A_UTF16Char*);
  A_Err (*AEGP_GetItemLabel)(AEGP_ItemH, AEGP_LabelID*);
  A_Err (*AEGP_SetItemLabel)(AEGP_ItemH, AEGP_LabelID);
  A_Err (*AEGP_GetItemMRUView)(AEGP_ItemH, AEGP_ItemViewP*);
};
struct A_Ratio {
  A_long num;
  A_u_long den;
};
struct AEGP_ItemSuite8 {
  A_Err (*AEGP_GetFirstProjItem)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_GetNextProjItem)(AEGP_ProjectH, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_PluginID, AEGP_ItemH, AEGP_MemHandle*);
  A_Err (*AEGP_SetItemName)(AEGP_ItemH, const A_UTF16Char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemParentFolder)(AEGP_ItemH, AEGP_ItemH);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_UTF16Char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemCommentLength)(AEGP_ItemH, A_u_long*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, A_u_long, A_char*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const A_char*);
  A_Err (*AEGP_GetItemLabel)(AEGP_ItemH, AEGP_LabelID*);
  A_Err (*AEGP_SetItemLabel)(AEGP_ItemH, AEGP_LabelID);
  A_Err (*AEGP_GetItemMRUView)(AEGP_ItemH, AEGP_ItemViewP*);
};
struct AEGP_ItemSuite7 {
  A_Err (*AEGP_GetFirstProjItem)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_GetNextProjItem)(AEGP_ProjectH, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_SetItemName)(AEGP_ItemH, const A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemParentFolder)(AEGP_ItemH, AEGP_ItemH);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemCommentLength)(AEGP_ItemH, A_u_long*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, A_u_long, A_char*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const A_char*);
  A_Err (*AEGP_GetItemLabel)(AEGP_ItemH, AEGP_LabelID*);
  A_Err (*AEGP_SetItemLabel)(AEGP_ItemH, AEGP_LabelID);
  A_Err (*AEGP_GetItemMRUView)(AEGP_ItemH, AEGP_ItemViewP*);
};
struct AEGP_ItemSuite6 {
  A_Err (*AEGP_GetFirstProjItem)(AEGP_ProjectH, AEGP_ItemH*);
  A_Err (*AEGP_GetNextProjItem)(AEGP_ProjectH, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_SetItemName)(AEGP_ItemH, const A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemParentFolder)(AEGP_ItemH, AEGP_ItemH);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemCommentLength)(AEGP_ItemH, A_u_long*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, A_u_long, A_char*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const A_char*);
  A_Err (*AEGP_GetItemLabel)(AEGP_ItemH, AEGP_LabelID*);
  A_Err (*AEGP_SetItemLabel)(AEGP_ItemH, AEGP_LabelID);
};
struct AEGP_ItemSuite5 {
  A_Err (*AEGP_GetNextItem)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemParentFolder)(AEGP_ItemH, AEGP_ItemH);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemCommentLength)(AEGP_ItemH, A_u_long*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, A_u_long, char*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const char*);
};
struct AEGP_ItemSuite4 {
  A_Err (*AEGP_GetNextItem)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_GetItemCommentLength)(AEGP_ItemH, A_u_long*);
  A_Err (*AEGP_GetItemComment)(AEGP_ItemH, A_u_long, char*);
  A_Err (*AEGP_SetItemComment)(AEGP_ItemH, const char*);
};
struct AEGP_ItemSuite3 {
  A_Err (*AEGP_GetNextItem)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_GetItemSolidColor)(AEGP_ItemH, AEGP_ColorVal*);
  A_Err (*AEGP_SetSolidColor)(AEGP_ItemH, AEGP_ColorVal);
  A_Err (*AEGP_SetSolidDimensions)(AEGP_ItemH, A_short, A_short);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
};
struct AEGP_ColorVal {
  A_FpLong alphaF;
  A_FpLong redF;
  A_FpLong greenF;
  A_FpLong blueF;
};
typedef _AEGP_SoundData** AEGP_SoundDataH;
struct AEGP_ItemSuite2 {
  A_Err (*AEGP_GetNextItem)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_GetItemSolidColor)(AEGP_ItemH, AEGP_ColorVal*);
  A_Err (*AEGP_SetSolidColor)(AEGP_ItemH, AEGP_ColorVal);
  A_Err (*AEGP_SetSolidDimensions)(AEGP_ItemH, A_short, A_short);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_SoundDataH*);
};
typedef A_long AEGP_SoundEncoding;
struct AEGP_SoundDataFormat {
  A_FpLong sample_rateF;
  AEGP_SoundEncoding encoding;
  A_long bytes_per_sampleL;
  A_long num_channelsL;
};
struct AEGP_ItemSuite1 {
  A_Err (*AEGP_GetNextItem)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetActiveItem)(AEGP_ItemH*);
  A_Err (*AEGP_IsItemSelected)(AEGP_ItemH, A_Boolean*);
  A_Err (*AEGP_SelectItem)(AEGP_ItemH, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetItemType)(AEGP_ItemH, AEGP_ItemType*);
  A_Err (*AEGP_GetTypeName)(AEGP_ItemType, A_char*);
  A_Err (*AEGP_GetItemName)(AEGP_ItemH, A_char*);
  A_Err (*AEGP_GetItemID)(AEGP_ItemH, A_long*);
  A_Err (*AEGP_GetItemFlags)(AEGP_ItemH, AEGP_ItemFlags*);
  A_Err (*AEGP_SetItemUseProxy)(AEGP_ItemH, A_Boolean);
  A_Err (*AEGP_GetItemParentFolder)(AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_GetItemDuration)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemCurrentTime)(AEGP_ItemH, A_Time*);
  A_Err (*AEGP_GetItemDimensions)(AEGP_ItemH, A_long*, A_long*);
  A_Err (*AEGP_GetItemPixelAspectRatio)(AEGP_ItemH, A_Ratio*);
  A_Err (*AEGP_DeleteItem)(AEGP_ItemH);
  A_Err (*AEGP_GetItemSolidColor)(AEGP_ItemH, AEGP_ColorVal*);
  A_Err (*AEGP_CreateNewFolder)(const A_char*, AEGP_ItemH, AEGP_ItemH*);
  A_Err (*AEGP_SetItemCurrentTime)(AEGP_ItemH, const A_Time*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_SoundDataH*);
};
typedef _AEGP_Comp** AEGP_CompH;
typedef A_long AEGP_CompFlags;
typedef _AEGP_Layer** AEGP_LayerH;
typedef _AEGP_Collection2** AEGP_Collection2H;
typedef _AEGPp_Stream** AEGP_StreamRefH;
struct AEGP_CompSuite12 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetShowBlendModes)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowBlendModes)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, A_Boolean, A_Boolean, AEGP_LayerH*);
  A_Err (*AEGP_CreateBoxTextLayerInComp)(AEGP_CompH, A_Boolean, A_FloatPoint, A_Boolean, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetCompDisplayDropFrame)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetCompDisplayDropFrame)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_ReorderCompSelection)(AEGP_CompH, A_long);
};
struct AEGP_DownsampleFactor {
  A_short xS;
  A_short yS;
};
struct AEGP_CompSuite11 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetShowBlendModes)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowBlendModes)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, A_Boolean, AEGP_LayerH*);
  A_Err (*AEGP_CreateBoxTextLayerInComp)(AEGP_CompH, A_Boolean, A_FloatPoint, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetCompDisplayDropFrame)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetCompDisplayDropFrame)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_ReorderCompSelection)(AEGP_CompH, A_long);
};
struct AEGP_CompSuite10 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowLayerNameOrSourceName)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetShowBlendModes)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetShowBlendModes)(AEGP_CompH, A_Boolean);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompMotionBlurAdaptiveSampleLimit)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, A_Boolean, AEGP_LayerH*);
  A_Err (*AEGP_CreateBoxTextLayerInComp)(AEGP_CompH, A_Boolean, A_FloatPoint, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetCompDisplayDropFrame)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetCompDisplayDropFrame)(AEGP_CompH, A_Boolean);
};
struct AEGP_CompSuite9 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, A_Boolean, AEGP_LayerH*);
  A_Err (*AEGP_CreateBoxTextLayerInComp)(AEGP_CompH, A_Boolean, A_FloatPoint, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetCompDisplayDropFrame)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetCompDisplayDropFrame)(AEGP_CompH, A_Boolean);
};
struct AEGP_CompSuite8 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateBoxTextLayerInComp)(AEGP_CompH, A_FloatPoint, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetCompDisplayDropFrame)(AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_SetCompDisplayDropFrame)(AEGP_CompH, A_Boolean);
};
struct AEGP_CompSuite7 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_UTF16Char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_UTF16Char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_UTF16Char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_UTF16Char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
};
struct AEGP_CompSuite6 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long*);
  A_Err (*AEGP_SetCompSuggestedMotionBlurSamples)(AEGP_CompH, A_long);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, const A_Time*, const A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
  A_Err (*AEGP_CreateVectorLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_GetNewCompMarkerStream)(AEGP_PluginID, AEGP_CompH, AEGP_StreamRefH*);
};
struct AEGP_CompSuite5 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_SetCompBGColor)(AEGP_CompH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, A_Time*, A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetMostRecentlyUsedComp)(AEGP_CompH*);
};
struct AEGP_CompSuite4 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, A_Time*, A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_Collection2H*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_Collection2H);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_SetCompDimensions)(AEGP_CompH, A_long, A_long);
  A_Err (*AEGP_DuplicateComp)(AEGP_CompH, AEGP_CompH*);
  A_Err (*AEGP_GetCompFrameDuration)(AEGP_CompH, A_Time*);
};
typedef _AEGP_Collection** AEGP_CollectionH;
struct AEGP_CompSuite3 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_SetCompFrameRate)(AEGP_CompH, const A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, A_Time*, A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_char*, A_FloatPoint, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_CollectionH*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_CollectionH);
  A_Err (*AEGP_GetCompDisplayStartTime)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_SetCompPixelAspectRatio)(AEGP_CompH, const A_Ratio*);
  A_Err (*AEGP_CreateTextLayerInComp)(AEGP_CompH, AEGP_LayerH*);
};
struct AEGP_CompSuite2 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_SetCompDownsampleFactor)(AEGP_CompH, const AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, A_Time*, A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_ItemH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_CreateCameraInComp)(const A_char*, A_FloatPoint, AEGP_ItemH, AEGP_LayerH*);
  A_Err (*AEGP_CreateLightInComp)(const A_char*, A_FloatPoint, AEGP_ItemH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_CompH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_CollectionH*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_CollectionH);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_CreateNullInComp)(const A_char*, AEGP_CompH, const A_Time*, AEGP_LayerH*);
};
struct AEGP_CompSuite1 {
  A_Err (*AEGP_GetCompFromItem)(AEGP_ItemH, AEGP_CompH*);
  A_Err (*AEGP_GetItemFromComp)(AEGP_CompH, AEGP_ItemH*);
  A_Err (*AEGP_GetCompDownsampleFactor)(AEGP_CompH, AEGP_DownsampleFactor*);
  A_Err (*AEGP_GetCompBGColor)(AEGP_CompH, AEGP_ColorVal*);
  A_Err (*AEGP_GetCompFlags)(AEGP_CompH, AEGP_CompFlags*);
  A_Err (*AEGP_GetCompFramerate)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_GetCompShutterAnglePhase)(AEGP_CompH, A_Ratio*, A_Ratio*);
  A_Err (*AEGP_GetCompShutterFrameRange)(AEGP_CompH, const A_Time*, A_Time*, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaStart)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_GetCompWorkAreaDuration)(AEGP_CompH, A_Time*);
  A_Err (*AEGP_SetCompWorkAreaStartAndDuration)(AEGP_CompH, A_Time*, A_Time*);
  A_Err (*AEGP_CreateSolidInComp)(const A_char*, A_long, A_long, const AEGP_ColorVal*, AEGP_ItemH, AEGP_LayerH*);
  A_Err (*AEGP_CreateComp)(AEGP_ItemH, const A_char*, A_long, A_long, const A_Ratio*, const A_Time*, const A_Ratio*, AEGP_ItemH*);
  A_Err (*AEGP_GetNewCollectionFromCompSelection)(AEGP_PluginID, AEGP_CompH, AEGP_CollectionH*);
  A_Err (*AEGP_SetSelection)(AEGP_CompH, AEGP_CollectionH);
  A_Err (*AEGP_SetCompDisplayStartTime)(AEGP_CompH, const A_Time*);
  A_Err (*AEGP_SetCompDuration)(AEGP_CompH, const A_Time*);
};
typedef A_u_long AEGP_MemSize;
typedef A_long AEGP_MemFlag;
struct AEGP_MemorySuite1 {
  A_Err (*AEGP_NewMemHandle)(AEGP_PluginID, const A_char*, AEGP_MemSize, AEGP_MemFlag, AEGP_MemHandle*);
  A_Err (*AEGP_FreeMemHandle)(AEGP_MemHandle);
  A_Err (*AEGP_LockMemHandle)(AEGP_MemHandle, void**);
  A_Err (*AEGP_UnlockMemHandle)(AEGP_MemHandle);
  A_Err (*AEGP_GetMemHandleSize)(AEGP_MemHandle, AEGP_MemSize*);
  A_Err (*AEGP_ResizeMemHandle)(const A_char*, AEGP_MemSize, AEGP_MemHandle);
  A_Err (*AEGP_SetMemReportingOn)(A_Boolean);
  A_Err (*AEGP_GetMemStats)(AEGP_PluginID, A_long*, A_long*);
};
typedef A_short AEGP_LayerQuality;
typedef A_long AEGP_LayerFlags;
typedef A_short AEGP_LTimeMode;
typedef A_long AEGP_ObjectType;
typedef A_long AEGP_LayerIDVal;
typedef A_short AEGP_LayerSamplingQuality;
typedef A_long AEGP_TrackMatte;
struct AEGP_LayerSuite9 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_PluginID, AEGP_LayerH, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_UTF16Char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerFromLayerID)(AEGP_CompH, AEGP_LayerIDVal, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerLabel)(AEGP_LayerH, AEGP_LabelID*);
  A_Err (*AEGP_SetLayerLabel)(AEGP_LayerH, AEGP_LabelID);
  A_Err (*AEGP_GetLayerSamplingQuality)(AEGP_LayerH, AEGP_LayerSamplingQuality*);
  A_Err (*AEGP_SetLayerSamplingQuality)(AEGP_LayerH, AEGP_LayerSamplingQuality);
  A_Err (*AEGP_GetTrackMatteLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetTrackMatte)(AEGP_LayerH, AEGP_LayerH, AEGP_TrackMatte);
  A_Err (*AEGP_RemoveTrackMatte)(AEGP_LayerH);
};
typedef A_long AEGP_TransferFlags;
struct AEGP_LayerTransferMode {
  PF_TransferMode mode;
  AEGP_TransferFlags flags;
  AEGP_TrackMatte track_matte;
};
struct A_FloatRect {
  A_FpLong left;
  A_FpLong top;
  A_FpLong right;
  A_FpLong bottom;
};
struct A_Matrix4 {
  A_FpLong mat[4][4];
};
struct AEGP_LayerSuite8 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_PluginID, AEGP_LayerH, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_UTF16Char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerFromLayerID)(AEGP_CompH, AEGP_LayerIDVal, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerLabel)(AEGP_LayerH, AEGP_LabelID*);
  A_Err (*AEGP_SetLayerLabel)(AEGP_LayerH, AEGP_LabelID);
  A_Err (*AEGP_GetLayerSamplingQuality)(AEGP_LayerH, AEGP_LayerSamplingQuality*);
  A_Err (*AEGP_SetLayerSamplingQuality)(AEGP_LayerH, AEGP_LayerSamplingQuality);
};
struct AEGP_LayerSuite7 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_PluginID, AEGP_LayerH, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_UTF16Char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerFromLayerID)(AEGP_CompH, AEGP_LayerIDVal, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerLabel)(AEGP_LayerH, AEGP_LabelID*);
  A_Err (*AEGP_SetLayerLabel)(AEGP_LayerH, AEGP_LabelID);
};
struct AEGP_LayerSuite6 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_PluginID, AEGP_LayerH, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_UTF16Char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerFromLayerID)(AEGP_CompH, AEGP_LayerIDVal, AEGP_LayerH*);
};
struct AEGP_LayerSuite5 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_LayerH, A_char*, A_char*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_GetLayerFromLayerID)(AEGP_CompH, AEGP_LayerIDVal, AEGP_LayerH*);
};
struct AEGP_LayerSuite4 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerSourceItemID)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_LayerH, A_char*, A_char*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
  A_Err (*AEGP_DuplicateLayer)(AEGP_LayerH, AEGP_LayerH*);
};
struct AEGP_LayerSuite3 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_LayerH, A_char*, A_char*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
  A_Err (*AEGP_DeleteLayer)(AEGP_LayerH);
};
struct AEGP_LayerSuite1 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_LayerH, A_char*, A_char*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_char*);
};
struct AEGP_LayerSuite2 {
  A_Err (*AEGP_GetCompNumLayers)(AEGP_CompH, A_long*);
  A_Err (*AEGP_GetCompLayerByIndex)(AEGP_CompH, A_long, AEGP_LayerH*);
  A_Err (*AEGP_GetActiveLayer)(AEGP_LayerH*);
  A_Err (*AEGP_GetLayerIndex)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerSourceItem)(AEGP_LayerH, AEGP_ItemH*);
  A_Err (*AEGP_GetLayerParentComp)(AEGP_LayerH, AEGP_CompH*);
  A_Err (*AEGP_GetLayerName)(AEGP_LayerH, A_char*, A_char*);
  A_Err (*AEGP_GetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality*);
  A_Err (*AEGP_SetLayerQuality)(AEGP_LayerH, AEGP_LayerQuality);
  A_Err (*AEGP_GetLayerFlags)(AEGP_LayerH, AEGP_LayerFlags*);
  A_Err (*AEGP_SetLayerFlag)(AEGP_LayerH, AEGP_LayerFlags, A_Boolean);
  A_Err (*AEGP_IsLayerVideoReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayerAudioReallyOn)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_GetLayerCurrentTime)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerInPoint)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_GetLayerDuration)(AEGP_LayerH, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_SetLayerInPointAndDuration)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, const A_Time*);
  A_Err (*AEGP_GetLayerOffset)(AEGP_LayerH, A_Time*);
  A_Err (*AEGP_SetLayerOffset)(AEGP_LayerH, const A_Time*);
  A_Err (*AEGP_GetLayerStretch)(AEGP_LayerH, A_Ratio*);
  A_Err (*AEGP_SetLayerStretch)(AEGP_LayerH, const A_Ratio*);
  A_Err (*AEGP_GetLayerTransferMode)(AEGP_LayerH, AEGP_LayerTransferMode*);
  A_Err (*AEGP_SetLayerTransferMode)(AEGP_LayerH, const AEGP_LayerTransferMode*);
  A_Err (*AEGP_IsAddLayerValid)(AEGP_ItemH, AEGP_CompH, A_Boolean*);
  A_Err (*AEGP_AddLayer)(AEGP_ItemH, AEGP_CompH, AEGP_LayerH*);
  A_Err (*AEGP_ReorderLayer)(AEGP_LayerH, A_long);
  A_Err (*AEGP_GetLayerMaskedBounds)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_FloatRect*);
  A_Err (*AEGP_GetLayerObjectType)(AEGP_LayerH, AEGP_ObjectType*);
  A_Err (*AEGP_IsLayer3D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsLayer2D)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_IsVideoActive)(AEGP_LayerH, AEGP_LTimeMode, const A_Time*, A_Boolean*);
  A_Err (*AEGP_IsLayerUsedAsTrackMatte)(AEGP_LayerH, A_Boolean, A_Boolean*);
  A_Err (*AEGP_DoesLayerHaveTrackMatte)(AEGP_LayerH, A_Boolean*);
  A_Err (*AEGP_ConvertCompToLayerTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_ConvertLayerToCompTime)(AEGP_LayerH, const A_Time*, A_Time*);
  A_Err (*AEGP_GetLayerDancingRandValue)(AEGP_LayerH, const A_Time*, A_long*);
  A_Err (*AEGP_GetLayerID)(AEGP_LayerH, AEGP_LayerIDVal*);
  A_Err (*AEGP_GetLayerToWorldXform)(AEGP_LayerH, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_GetLayerToWorldXformFromView)(AEGP_LayerH, const A_Time*, const A_Time*, A_Matrix4*);
  A_Err (*AEGP_SetLayerName)(AEGP_LayerH, const A_char*);
  A_Err (*AEGP_GetLayerParent)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLayerParent)(AEGP_LayerH, AEGP_LayerH);
};
typedef A_long AEGP_LayerStream;
typedef A_long AEGP_KeyInterpolationMask;
typedef _AEGP_Effect** AEGP_EffectRefH;
typedef _AEGP_Mask** AEGP_MaskRefH;
typedef A_long AEGP_MaskStream;
typedef A_long AEGP_StreamFlags;
typedef A_long AEGP_StreamType;
struct AEGP_StreamSuite6 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetValidInterpolations)(AEGP_StreamRefH, AEGP_KeyInterpolationMask*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean, AEGP_MemHandle*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue2*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue2*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue2*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal2*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_UTF16Char*);
  A_Err (*AEGP_DuplicateStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetUniqueStreamID)(AEGP_StreamRefH, int32_t*);
};
typedef A_FpLong AEGP_FourDVal[4];
struct AEGP_ThreeDVal {
  A_FpLong x;
  A_FpLong y;
  A_FpLong z;
};
struct AEGP_TwoDVal {
  A_FpLong x;
  A_FpLong y;
};
typedef A_FpLong AEGP_OneDVal;
typedef void* A_Handle;
typedef A_Handle AEGP_ArbBlockVal;
typedef _AEGP_MarkerVal* AEGP_MarkerValP;
typedef A_long AEGP_MaskIDVal;
typedef _AEGP_MaskOutline** AEGP_MaskOutlineValH;
typedef _AEGP_TextDocument** AEGP_TextDocumentH;
union AEGP_StreamVal2 {
  AEGP_FourDVal four_d;
  AEGP_ThreeDVal three_d;
  AEGP_TwoDVal two_d;
  AEGP_OneDVal one_d;
  AEGP_ColorVal color;
  AEGP_ArbBlockVal arbH;
  AEGP_MarkerValP markerP;
  AEGP_LayerIDVal layer_id;
  AEGP_MaskIDVal mask_id;
  AEGP_MaskOutlineValH mask;
  AEGP_TextDocumentH text_documentH;
};
struct AEGP_StreamValue2 {
  AEGP_StreamRefH streamH;
  AEGP_StreamVal2 val;
};
struct AEGP_StreamSuite5 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetValidInterpolations)(AEGP_StreamRefH, AEGP_KeyInterpolationMask*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean, AEGP_MemHandle*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue2*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue2*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue2*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal2*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_UTF16Char*);
  A_Err (*AEGP_DuplicateStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
};
struct AEGP_StreamSuite4 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetValidInterpolations)(AEGP_StreamRefH, AEGP_KeyInterpolationMask*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean, AEGP_MemHandle*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue2*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue2*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue2*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal2*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_DuplicateStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
};
struct AEGP_StreamSuite3 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetValidInterpolations)(AEGP_StreamRefH, AEGP_KeyInterpolationMask*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue2*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue2*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue2*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal2*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_DuplicateStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
};
struct AEGP_StreamSuite2 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetValidInterpolations)(AEGP_StreamRefH, AEGP_KeyInterpolationMask*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_DuplicateStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
};
typedef AEGP_MarkerVal** AEGP_MarkerValH;
union AEGP_StreamVal {
  AEGP_FourDVal four_d;
  AEGP_ThreeDVal three_d;
  AEGP_TwoDVal two_d;
  AEGP_OneDVal one_d;
  AEGP_ColorVal color;
  AEGP_ArbBlockVal arbH;
  AEGP_MarkerValH markerH;
  AEGP_LayerIDVal layer_id;
  AEGP_MaskIDVal mask_id;
  AEGP_MaskOutlineValH mask;
  AEGP_TextDocumentH text_documentH;
};
struct AEGP_StreamValue {
  AEGP_StreamRefH streamH;
  AEGP_StreamVal val;
};
struct AEGP_MarkerVal {
  A_char nameAC[64];
  A_char urlAC[1024];
  A_char targetAC[128];
  A_char chapterAC[128];
};
struct AEGP_StreamSuite1 {
  A_Err (*AEGP_IsStreamLegal)(AEGP_LayerH, AEGP_LayerStream, A_Boolean*);
  A_Err (*AEGP_CanVaryOverTime)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetNewLayerStream)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerStream, AEGP_StreamRefH*);
  A_Err (*AEGP_GetEffectNumParamStreams)(AEGP_EffectRefH, A_long*);
  A_Err (*AEGP_GetNewEffectStreamByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewMaskStream)(AEGP_PluginID, AEGP_MaskRefH, AEGP_MaskStream, AEGP_StreamRefH*);
  A_Err (*AEGP_DisposeStream)(AEGP_StreamRefH);
  A_Err (*AEGP_GetStreamName)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamUnitsText)(AEGP_StreamRefH, A_Boolean, A_char*);
  A_Err (*AEGP_GetStreamProperties)(AEGP_StreamRefH, AEGP_StreamFlags*, A_FpLong*, A_FpLong*);
  A_Err (*AEGP_IsStreamTimevarying)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamType)(AEGP_StreamRefH, AEGP_StreamType*);
  A_Err (*AEGP_GetNewStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamValue*);
  A_Err (*AEGP_DisposeStreamValue)(AEGP_StreamValue*);
  A_Err (*AEGP_SetStreamValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamValue*);
  A_Err (*AEGP_GetLayerStreamValue)(AEGP_LayerH, AEGP_LayerStream, AEGP_LTimeMode, const A_Time*, A_Boolean, AEGP_StreamVal*, AEGP_StreamType*);
  A_Err (*AEGP_GetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetExpressionState)(AEGP_PluginID, AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetExpression)(AEGP_PluginID, AEGP_StreamRefH, AEGP_MemHandle*);
  A_Err (*AEGP_SetExpression)(AEGP_PluginID, AEGP_StreamRefH, const A_char*);
};
typedef A_long AEGP_StreamGroupingType;
typedef A_u_long AEGP_DynStreamFlags;
struct AEGP_DynamicStreamSuite4 {
  A_Err (*AEGP_GetNewStreamRefForLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewStreamRefForMask)(AEGP_PluginID, AEGP_MaskRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamDepth)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetStreamGroupingType)(AEGP_StreamRefH, AEGP_StreamGroupingType*);
  A_Err (*AEGP_GetNumStreamsInGroup)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetDynamicStreamFlags)(AEGP_StreamRefH, AEGP_DynStreamFlags*);
  A_Err (*AEGP_SetDynamicStreamFlag)(AEGP_StreamRefH, AEGP_DynStreamFlags, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetNewStreamRefByIndex)(AEGP_PluginID, AEGP_StreamRefH, A_long, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewStreamRefByMatchname)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_DeleteStream)(AEGP_StreamRefH);
  A_Err (*AEGP_ReorderStream)(AEGP_StreamRefH, A_long);
  A_Err (*AEGP_DuplicateStream)(AEGP_PluginID, AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_SetStreamName)(AEGP_StreamRefH, const A_UTF16Char*);
  A_Err (*AEGP_CanAddStream)(AEGP_StreamRefH, const A_char*, A_Boolean*);
  A_Err (*AEGP_AddStream)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_GetMatchName)(AEGP_StreamRefH, A_char*);
  A_Err (*AEGP_GetNewParentStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamIsModified)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamIndexInParent)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_IsSeparationLeader)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_AreDimensionsSeparated)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_SetDimensionsSeparated)(AEGP_StreamRefH, A_Boolean);
  A_Err (*AEGP_GetSeparationFollower)(AEGP_StreamRefH, A_short, AEGP_StreamRefH*);
  A_Err (*AEGP_IsSeparationFollower)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetSeparationLeader)(AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetSeparationDimension)(AEGP_StreamRefH, A_short*);
};
struct AEGP_DynamicStreamSuite1 {
  A_Err (*AEGP_GetNewStreamRefForLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamDepth)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetStreamGroupingType)(AEGP_StreamRefH, AEGP_StreamGroupingType*);
  A_Err (*AEGP_GetNumStreamsInGroup)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetDynamicStreamFlags)(AEGP_StreamRefH, AEGP_DynStreamFlags*);
  A_Err (*AEGP_SetDynamicStreamFlag)(AEGP_StreamRefH, AEGP_DynStreamFlags, A_Boolean);
  A_Err (*AEGP_GetNewStreamRefByIndex)(AEGP_PluginID, AEGP_StreamRefH, A_long, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewStreamRefByMatchname)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_DeleteStream)(AEGP_StreamRefH);
  A_Err (*AEGP_ReorderStream)(AEGP_StreamRefH, A_long);
  A_Err (*AEGP_DuplicateStream)(AEGP_PluginID, AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_SetStreamName)(AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_CanAddStream)(AEGP_StreamRefH, const A_char*, A_Boolean*);
  A_Err (*AEGP_AddStream)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_GetMatchName)(AEGP_StreamRefH, A_char*);
  A_Err (*AEGP_GetNewParentStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamIsModified)(AEGP_StreamRefH, A_Boolean*);
};
struct AEGP_DynamicStreamSuite2 {
  A_Err (*AEGP_GetNewStreamRefForLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamDepth)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetStreamGroupingType)(AEGP_StreamRefH, AEGP_StreamGroupingType*);
  A_Err (*AEGP_GetNumStreamsInGroup)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetDynamicStreamFlags)(AEGP_StreamRefH, AEGP_DynStreamFlags*);
  A_Err (*AEGP_SetDynamicStreamFlag)(AEGP_StreamRefH, AEGP_DynStreamFlags, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetNewStreamRefByIndex)(AEGP_PluginID, AEGP_StreamRefH, A_long, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewStreamRefByMatchname)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_DeleteStream)(AEGP_StreamRefH);
  A_Err (*AEGP_ReorderStream)(AEGP_StreamRefH, A_long);
  A_Err (*AEGP_DuplicateStream)(AEGP_PluginID, AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_SetStreamName)(AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_CanAddStream)(AEGP_StreamRefH, const A_char*, A_Boolean*);
  A_Err (*AEGP_AddStream)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_GetMatchName)(AEGP_StreamRefH, A_char*);
  A_Err (*AEGP_GetNewParentStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamIsModified)(AEGP_StreamRefH, A_Boolean*);
};
struct AEGP_DynamicStreamSuite3 {
  A_Err (*AEGP_GetNewStreamRefForLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamDepth)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetStreamGroupingType)(AEGP_StreamRefH, AEGP_StreamGroupingType*);
  A_Err (*AEGP_GetNumStreamsInGroup)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetDynamicStreamFlags)(AEGP_StreamRefH, AEGP_DynStreamFlags*);
  A_Err (*AEGP_SetDynamicStreamFlag)(AEGP_StreamRefH, AEGP_DynStreamFlags, A_Boolean, A_Boolean);
  A_Err (*AEGP_GetNewStreamRefByIndex)(AEGP_PluginID, AEGP_StreamRefH, A_long, AEGP_StreamRefH*);
  A_Err (*AEGP_GetNewStreamRefByMatchname)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_DeleteStream)(AEGP_StreamRefH);
  A_Err (*AEGP_ReorderStream)(AEGP_StreamRefH, A_long);
  A_Err (*AEGP_DuplicateStream)(AEGP_PluginID, AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_SetStreamName)(AEGP_StreamRefH, const A_char*);
  A_Err (*AEGP_CanAddStream)(AEGP_StreamRefH, const A_char*, A_Boolean*);
  A_Err (*AEGP_AddStream)(AEGP_PluginID, AEGP_StreamRefH, const A_char*, AEGP_StreamRefH*);
  A_Err (*AEGP_GetMatchName)(AEGP_StreamRefH, A_char*);
  A_Err (*AEGP_GetNewParentStreamRef)(AEGP_PluginID, AEGP_StreamRefH, AEGP_StreamRefH*);
  A_Err (*AEGP_GetStreamIsModified)(AEGP_StreamRefH, A_Boolean*);
  A_Err (*AEGP_GetStreamIndexInParent)(AEGP_StreamRefH, A_long*);
};
typedef A_long AEGP_KeyframeIndex;
typedef A_long AEGP_KeyframeFlags;
typedef A_long AEGP_KeyframeInterpolationType;
typedef _AEGP_AddKeyframesInfo** AEGP_AddKeyframesInfoH;
struct AEGP_KeyframeSuite5 {
  A_Err (*AEGP_GetStreamNumKFs)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetKeyframeTime)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_InsertKeyframe)(AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, AEGP_KeyframeIndex*);
  A_Err (*AEGP_DeleteKeyframe)(AEGP_StreamRefH, AEGP_KeyframeIndex);
  A_Err (*AEGP_GetNewKeyframeValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue2*);
  A_Err (*AEGP_SetKeyframeValue)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue2*);
  A_Err (*AEGP_GetStreamValueDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetStreamTemporalDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetNewKeyframeSpatialTangents)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue2*, AEGP_StreamValue2*);
  A_Err (*AEGP_SetKeyframeSpatialTangents)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue2*, const AEGP_StreamValue2*);
  A_Err (*AEGP_GetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, AEGP_KeyframeEase*, AEGP_KeyframeEase*);
  A_Err (*AEGP_SetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, const AEGP_KeyframeEase*, const AEGP_KeyframeEase*);
  A_Err (*AEGP_GetKeyframeFlags)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags*);
  A_Err (*AEGP_SetKeyframeFlag)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags, A_Boolean);
  A_Err (*AEGP_GetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType*, AEGP_KeyframeInterpolationType*);
  A_Err (*AEGP_SetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType, AEGP_KeyframeInterpolationType);
  A_Err (*AEGP_StartAddKeyframes)(AEGP_StreamRefH, AEGP_AddKeyframesInfoH*);
  A_Err (*AEGP_AddKeyframes)(AEGP_AddKeyframesInfoH, AEGP_LTimeMode, const A_Time*, A_long*);
  A_Err (*AEGP_SetAddKeyframe)(AEGP_AddKeyframesInfoH, A_long, const AEGP_StreamValue2*);
  A_Err (*AEGP_EndAddKeyframes)(A_Boolean, AEGP_AddKeyframesInfoH);
  A_Err (*AEGP_GetKeyframeLabelColorIndex)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long*);
  A_Err (*AEGP_SetKeyframeLabelColorIndex)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long);
};
struct AEGP_KeyframeEase {
  A_FpLong speedF;
  A_FpLong influenceF;
};
struct AEGP_KeyframeSuite4 {
  A_Err (*AEGP_GetStreamNumKFs)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetKeyframeTime)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_InsertKeyframe)(AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, AEGP_KeyframeIndex*);
  A_Err (*AEGP_DeleteKeyframe)(AEGP_StreamRefH, AEGP_KeyframeIndex);
  A_Err (*AEGP_GetNewKeyframeValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue2*);
  A_Err (*AEGP_SetKeyframeValue)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue2*);
  A_Err (*AEGP_GetStreamValueDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetStreamTemporalDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetNewKeyframeSpatialTangents)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue2*, AEGP_StreamValue2*);
  A_Err (*AEGP_SetKeyframeSpatialTangents)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue2*, const AEGP_StreamValue2*);
  A_Err (*AEGP_GetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, AEGP_KeyframeEase*, AEGP_KeyframeEase*);
  A_Err (*AEGP_SetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, const AEGP_KeyframeEase*, const AEGP_KeyframeEase*);
  A_Err (*AEGP_GetKeyframeFlags)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags*);
  A_Err (*AEGP_SetKeyframeFlag)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags, A_Boolean);
  A_Err (*AEGP_GetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType*, AEGP_KeyframeInterpolationType*);
  A_Err (*AEGP_SetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType, AEGP_KeyframeInterpolationType);
  A_Err (*AEGP_StartAddKeyframes)(AEGP_StreamRefH, AEGP_AddKeyframesInfoH*);
  A_Err (*AEGP_AddKeyframes)(AEGP_AddKeyframesInfoH, AEGP_LTimeMode, const A_Time*, A_long*);
  A_Err (*AEGP_SetAddKeyframe)(AEGP_AddKeyframesInfoH, A_long, const AEGP_StreamValue2*);
  A_Err (*AEGP_EndAddKeyframes)(A_Boolean, AEGP_AddKeyframesInfoH);
};
struct AEGP_KeyframeSuite3 {
  A_Err (*AEGP_GetStreamNumKFs)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetKeyframeTime)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_InsertKeyframe)(AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, AEGP_KeyframeIndex*);
  A_Err (*AEGP_DeleteKeyframe)(AEGP_StreamRefH, AEGP_KeyframeIndex);
  A_Err (*AEGP_GetNewKeyframeValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeValue)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*);
  A_Err (*AEGP_GetStreamValueDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetStreamTemporalDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetNewKeyframeSpatialTangents)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeSpatialTangents)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*, const AEGP_StreamValue*);
  A_Err (*AEGP_GetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, AEGP_KeyframeEase*, AEGP_KeyframeEase*);
  A_Err (*AEGP_SetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, const AEGP_KeyframeEase*, const AEGP_KeyframeEase*);
  A_Err (*AEGP_GetKeyframeFlags)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags*);
  A_Err (*AEGP_SetKeyframeFlag)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags, A_Boolean);
  A_Err (*AEGP_GetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType*, AEGP_KeyframeInterpolationType*);
  A_Err (*AEGP_SetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType, AEGP_KeyframeInterpolationType);
  A_Err (*AEGP_StartAddKeyframes)(AEGP_StreamRefH, AEGP_AddKeyframesInfoH*);
  A_Err (*AEGP_AddKeyframes)(AEGP_AddKeyframesInfoH, AEGP_LTimeMode, const A_Time*, A_long*);
  A_Err (*AEGP_SetAddKeyframe)(AEGP_AddKeyframesInfoH, A_long, const AEGP_StreamValue*);
  A_Err (*AEGP_EndAddKeyframes)(A_Boolean, AEGP_AddKeyframesInfoH);
};
struct AEGP_KeyframeSuite2 {
  A_Err (*AEGP_GetStreamNumKFs)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetKeyframeTime)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_InsertKeyframe)(AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, AEGP_KeyframeIndex*);
  A_Err (*AEGP_DeleteKeyframe)(AEGP_StreamRefH, AEGP_KeyframeIndex);
  A_Err (*AEGP_GetNewKeyframeValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeValue)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*);
  A_Err (*AEGP_GetStreamValueDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetStreamTemporalDimensionality)(AEGP_StreamRefH, A_short*);
  A_Err (*AEGP_GetNewKeyframeSpatialTangents)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeSpatialTangents)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*, const AEGP_StreamValue*);
  A_Err (*AEGP_GetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, AEGP_KeyframeEase*, AEGP_KeyframeEase*);
  A_Err (*AEGP_SetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, const AEGP_KeyframeEase*, const AEGP_KeyframeEase*);
  A_Err (*AEGP_GetKeyframeFlags)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags*);
  A_Err (*AEGP_SetKeyframeFlag)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags, A_Boolean);
  A_Err (*AEGP_GetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType*, AEGP_KeyframeInterpolationType*);
  A_Err (*AEGP_SetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType, AEGP_KeyframeInterpolationType);
  A_Err (*AEGP_StartAddKeyframes)(AEGP_StreamRefH, AEGP_AddKeyframesInfoH*);
  A_Err (*AEGP_AddKeyframes)(AEGP_AddKeyframesInfoH, AEGP_LTimeMode, const A_Time*, A_long*);
  A_Err (*AEGP_SetAddKeyframe)(AEGP_AddKeyframesInfoH, A_long, const AEGP_StreamValue*);
  A_Err (*AEGP_EndAddKeyframes)(A_Boolean, AEGP_AddKeyframesInfoH);
};
struct AEGP_KeyframeSuite1 {
  A_Err (*AEGP_GetStreamNumKFs)(AEGP_StreamRefH, A_long*);
  A_Err (*AEGP_GetKeyframeTime)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_LTimeMode, A_Time*);
  A_Err (*AEGP_InsertKeyframe)(AEGP_StreamRefH, AEGP_LTimeMode, const A_Time*, AEGP_KeyframeIndex*);
  A_Err (*AEGP_DeleteKeyframe)(AEGP_StreamRefH, AEGP_KeyframeIndex);
  A_Err (*AEGP_GetNewKeyframeValue)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeValue)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*);
  A_Err (*AEGP_GetStreamValueDimensionality)(AEGP_StreamRefH, short*);
  A_Err (*AEGP_GetStreamTemporalDimensionality)(AEGP_StreamRefH, short*);
  A_Err (*AEGP_GetNewKeyframeSpatialTangents)(AEGP_PluginID, AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_StreamValue*, AEGP_StreamValue*);
  A_Err (*AEGP_SetKeyframeSpatialTangents)(AEGP_StreamRefH, AEGP_KeyframeIndex, const AEGP_StreamValue*, const AEGP_StreamValue*);
  A_Err (*AEGP_GetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, AEGP_KeyframeEase*, AEGP_KeyframeEase*);
  A_Err (*AEGP_SetKeyframeTemporalEase)(AEGP_StreamRefH, AEGP_KeyframeIndex, A_long, const AEGP_KeyframeEase*, const AEGP_KeyframeEase*);
  A_Err (*AEGP_GetKeyframeFlags)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags*);
  A_Err (*AEGP_SetKeyframeFlag)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeFlags, A_Boolean);
  A_Err (*AEGP_GetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType*, AEGP_KeyframeInterpolationType*);
  A_Err (*AEGP_SetKeyframeInterpolation)(AEGP_StreamRefH, AEGP_KeyframeIndex, AEGP_KeyframeInterpolationType, AEGP_KeyframeInterpolationType);
};
typedef A_long AEGP_EffectIndex;
typedef A_long AEGP_InstalledEffectKey;
typedef A_long AEGP_EffectFlags;
typedef A_long PF_Cmd;
struct AEGP_EffectSuite5 {
  A_Err (*AEGP_GetLayerNumEffects)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerEffectByIndex)(AEGP_PluginID, AEGP_LayerH, AEGP_EffectIndex, AEGP_EffectRefH*);
  A_Err (*AEGP_GetInstalledKeyFromLayerEffect)(AEGP_EffectRefH, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectParamUnionByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, PF_ParamType*, PF_ParamDefUnion*);
  A_Err (*AEGP_GetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags*);
  A_Err (*AEGP_SetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags, AEGP_EffectFlags);
  A_Err (*AEGP_ReorderEffect)(AEGP_EffectRefH, A_long);
  A_Err (*AEGP_EffectCallGeneric)(AEGP_PluginID, AEGP_EffectRefH, const A_Time*, PF_Cmd, void*);
  A_Err (*AEGP_DisposeEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_ApplyEffect)(AEGP_PluginID, AEGP_LayerH, AEGP_InstalledEffectKey, AEGP_EffectRefH*);
  A_Err (*AEGP_DeleteLayerEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_GetNumInstalledEffects)(A_long*);
  A_Err (*AEGP_GetNextInstalledEffect)(AEGP_InstalledEffectKey, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectMatchName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectCategory)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_DuplicateEffect)(AEGP_EffectRefH, AEGP_EffectRefH*);
  A_Err (*AEGP_NumEffectMask)(AEGP_EffectRefH, A_u_long*);
  A_Err (*AEGP_GetEffectMaskID)(AEGP_EffectRefH, A_u_long, AEGP_MaskIDVal*);
  A_Err (*AEGP_AddEffectMask)(AEGP_EffectRefH, AEGP_MaskIDVal, AEGP_StreamRefH*);
  A_Err (*AEGP_RemoveEffectMask)(AEGP_EffectRefH, AEGP_MaskIDVal);
  A_Err (*AEGP_SetEffectMask)(AEGP_EffectRefH, A_u_long, AEGP_MaskIDVal, AEGP_StreamRefH*);
  A_Err (*AEGP_GetIsInternalEffect)(AEGP_InstalledEffectKey, A_Boolean*);
};
struct AEGP_EffectSuite1 {
  A_Err (*AEGP_GetLayerNumEffects)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerEffectByIndex)(AEGP_PluginID, AEGP_LayerH, AEGP_EffectIndex, AEGP_EffectRefH*);
  A_Err (*AEGP_GetInstalledKeyFromLayerEffect)(AEGP_EffectRefH, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectParamUnionByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, PF_ParamType*, PF_ParamDefUnion*);
  A_Err (*AEGP_GetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags*);
  A_Err (*AEGP_SetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags, AEGP_EffectFlags);
  A_Err (*AEGP_ReorderEffect)(AEGP_EffectRefH, A_long);
  A_Err (*AEGP_EffectCallGeneric)(AEGP_PluginID, AEGP_EffectRefH, const A_Time*, void*);
  A_Err (*AEGP_DisposeEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_ApplyEffect)(AEGP_PluginID, AEGP_LayerH, AEGP_InstalledEffectKey, AEGP_EffectRefH*);
  A_Err (*AEGP_DeleteLayerEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_GetNumInstalledEffects)(A_long*);
  A_Err (*AEGP_GetNextInstalledEffect)(AEGP_InstalledEffectKey, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectMatchName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectCategory)(AEGP_InstalledEffectKey, A_char*);
};
struct AEGP_EffectSuite2 {
  A_Err (*AEGP_GetLayerNumEffects)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerEffectByIndex)(AEGP_PluginID, AEGP_LayerH, AEGP_EffectIndex, AEGP_EffectRefH*);
  A_Err (*AEGP_GetInstalledKeyFromLayerEffect)(AEGP_EffectRefH, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectParamUnionByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, PF_ParamType*, PF_ParamDefUnion*);
  A_Err (*AEGP_GetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags*);
  A_Err (*AEGP_SetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags, AEGP_EffectFlags);
  A_Err (*AEGP_ReorderEffect)(AEGP_EffectRefH, A_long);
  A_Err (*AEGP_EffectCallGeneric)(AEGP_PluginID, AEGP_EffectRefH, const A_Time*, void*);
  A_Err (*AEGP_DisposeEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_ApplyEffect)(AEGP_PluginID, AEGP_LayerH, AEGP_InstalledEffectKey, AEGP_EffectRefH*);
  A_Err (*AEGP_DeleteLayerEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_GetNumInstalledEffects)(A_long*);
  A_Err (*AEGP_GetNextInstalledEffect)(AEGP_InstalledEffectKey, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectMatchName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectCategory)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_DuplicateEffect)(AEGP_EffectRefH, AEGP_EffectRefH*);
};
struct AEGP_EffectSuite3 {
  A_Err (*AEGP_GetLayerNumEffects)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerEffectByIndex)(AEGP_PluginID, AEGP_LayerH, AEGP_EffectIndex, AEGP_EffectRefH*);
  A_Err (*AEGP_GetInstalledKeyFromLayerEffect)(AEGP_EffectRefH, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectParamUnionByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, PF_ParamType*, PF_ParamDefUnion*);
  A_Err (*AEGP_GetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags*);
  A_Err (*AEGP_SetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags, AEGP_EffectFlags);
  A_Err (*AEGP_ReorderEffect)(AEGP_EffectRefH, A_long);
  A_Err (*AEGP_EffectCallGeneric)(AEGP_PluginID, AEGP_EffectRefH, const A_Time*, PF_Cmd, void*);
  A_Err (*AEGP_DisposeEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_ApplyEffect)(AEGP_PluginID, AEGP_LayerH, AEGP_InstalledEffectKey, AEGP_EffectRefH*);
  A_Err (*AEGP_DeleteLayerEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_GetNumInstalledEffects)(A_long*);
  A_Err (*AEGP_GetNextInstalledEffect)(AEGP_InstalledEffectKey, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectMatchName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectCategory)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_DuplicateEffect)(AEGP_EffectRefH, AEGP_EffectRefH*);
};
struct AEGP_EffectSuite4 {
  A_Err (*AEGP_GetLayerNumEffects)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerEffectByIndex)(AEGP_PluginID, AEGP_LayerH, AEGP_EffectIndex, AEGP_EffectRefH*);
  A_Err (*AEGP_GetInstalledKeyFromLayerEffect)(AEGP_EffectRefH, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectParamUnionByIndex)(AEGP_PluginID, AEGP_EffectRefH, PF_ParamIndex, PF_ParamType*, PF_ParamDefUnion*);
  A_Err (*AEGP_GetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags*);
  A_Err (*AEGP_SetEffectFlags)(AEGP_EffectRefH, AEGP_EffectFlags, AEGP_EffectFlags);
  A_Err (*AEGP_ReorderEffect)(AEGP_EffectRefH, A_long);
  A_Err (*AEGP_EffectCallGeneric)(AEGP_PluginID, AEGP_EffectRefH, const A_Time*, PF_Cmd, void*);
  A_Err (*AEGP_DisposeEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_ApplyEffect)(AEGP_PluginID, AEGP_LayerH, AEGP_InstalledEffectKey, AEGP_EffectRefH*);
  A_Err (*AEGP_DeleteLayerEffect)(AEGP_EffectRefH);
  A_Err (*AEGP_GetNumInstalledEffects)(A_long*);
  A_Err (*AEGP_GetNextInstalledEffect)(AEGP_InstalledEffectKey, AEGP_InstalledEffectKey*);
  A_Err (*AEGP_GetEffectName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectMatchName)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_GetEffectCategory)(AEGP_InstalledEffectKey, A_char*);
  A_Err (*AEGP_DuplicateEffect)(AEGP_EffectRefH, AEGP_EffectRefH*);
  A_Err (*AEGP_NumEffectMask)(AEGP_EffectRefH, A_u_long*);
  A_Err (*AEGP_GetEffectMaskID)(AEGP_EffectRefH, A_u_long, AEGP_MaskIDVal*);
  A_Err (*AEGP_AddEffectMask)(AEGP_EffectRefH, AEGP_MaskIDVal, AEGP_StreamRefH*);
  A_Err (*AEGP_RemoveEffectMask)(AEGP_EffectRefH, AEGP_MaskIDVal);
  A_Err (*AEGP_SetEffectMask)(AEGP_EffectRefH, A_u_long, AEGP_MaskIDVal, AEGP_StreamRefH*);
};
typedef A_long AEGP_MaskIndex;
typedef A_u_char AEGP_MaskMBlur;
typedef A_u_char AEGP_MaskFeatherFalloff;
struct AEGP_MaskSuite6 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskInvert)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_SetMaskMode)(AEGP_MaskRefH, PF_MaskMode);
  A_Err (*AEGP_GetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur*);
  A_Err (*AEGP_SetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur);
  A_Err (*AEGP_GetMaskFeatherFalloff)(AEGP_MaskRefH, AEGP_MaskFeatherFalloff*);
  A_Err (*AEGP_SetMaskFeatherFalloff)(AEGP_MaskRefH, AEGP_MaskFeatherFalloff);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskColor)(AEGP_MaskRefH, AEGP_ColorVal*);
  A_Err (*AEGP_SetMaskColor)(AEGP_MaskRefH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetMaskLockState)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskLockState)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_DuplicateMask)(AEGP_MaskRefH, AEGP_MaskRefH*);
};
struct AEGP_MaskSuite5 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskInvert)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_SetMaskMode)(AEGP_MaskRefH, PF_MaskMode);
  A_Err (*AEGP_GetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur*);
  A_Err (*AEGP_SetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskColor)(AEGP_MaskRefH, AEGP_ColorVal*);
  A_Err (*AEGP_SetMaskColor)(AEGP_MaskRefH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetMaskLockState)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskLockState)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_DuplicateMask)(AEGP_MaskRefH, AEGP_MaskRefH*);
};
struct AEGP_MaskSuite4 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskInvert)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_SetMaskMode)(AEGP_MaskRefH, PF_MaskMode);
  A_Err (*AEGP_GetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur*);
  A_Err (*AEGP_SetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur);
  A_Err (*AEGP_GetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_SetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskColor)(AEGP_MaskRefH, AEGP_ColorVal*);
  A_Err (*AEGP_SetMaskColor)(AEGP_MaskRefH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetMaskLockState)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskLockState)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_DuplicateMask)(AEGP_MaskRefH, AEGP_MaskRefH*);
};
struct AEGP_MaskSuite3 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskInvert)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_SetMaskMode)(AEGP_MaskRefH, PF_MaskMode);
  A_Err (*AEGP_GetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur*);
  A_Err (*AEGP_SetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur);
  A_Err (*AEGP_GetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_SetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskColor)(AEGP_MaskRefH, AEGP_ColorVal*);
  A_Err (*AEGP_SetMaskColor)(AEGP_MaskRefH, const AEGP_ColorVal*);
  A_Err (*AEGP_GetMaskLockState)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskLockState)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskIsRotoBezier)(AEGP_MaskRefH, A_Boolean);
};
struct AEGP_MaskSuite1 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_GetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
};
struct AEGP_MaskSuite2 {
  A_Err (*AEGP_GetLayerNumMasks)(AEGP_LayerH, A_long*);
  A_Err (*AEGP_GetLayerMaskByIndex)(AEGP_LayerH, AEGP_MaskIndex, AEGP_MaskRefH*);
  A_Err (*AEGP_DisposeMask)(AEGP_MaskRefH);
  A_Err (*AEGP_GetMaskInvert)(AEGP_MaskRefH, A_Boolean*);
  A_Err (*AEGP_SetMaskInvert)(AEGP_MaskRefH, A_Boolean);
  A_Err (*AEGP_GetMaskMode)(AEGP_MaskRefH, PF_MaskMode*);
  A_Err (*AEGP_SetMaskMode)(AEGP_MaskRefH, PF_MaskMode);
  A_Err (*AEGP_GetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur*);
  A_Err (*AEGP_SetMaskMotionBlurState)(AEGP_MaskRefH, AEGP_MaskMBlur);
  A_Err (*AEGP_GetMaskName)(AEGP_MaskRefH, A_char*);
  A_Err (*AEGP_GetMaskID)(AEGP_MaskRefH, AEGP_MaskIDVal*);
  A_Err (*AEGP_CreateNewMask)(AEGP_LayerH, AEGP_MaskRefH*, A_long*);
  A_Err (*AEGP_DeleteMaskFromLayer)(AEGP_MaskRefH);
};
typedef A_long AEGP_VertexIndex;
typedef PF_PathVertex AEGP_MaskVertex;
typedef A_long AEGP_FeatherIndex;
struct AEGP_MaskOutlineSuite3 {
  A_Err (*AEGP_IsMaskOutlineOpen)(AEGP_MaskOutlineValH, A_Boolean*);
  A_Err (*AEGP_SetMaskOutlineOpen)(AEGP_MaskOutlineValH, A_Boolean);
  A_Err (*AEGP_GetMaskOutlineNumSegments)(AEGP_MaskOutlineValH, A_long*);
  A_Err (*AEGP_GetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, AEGP_MaskVertex*);
  A_Err (*AEGP_SetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, const AEGP_MaskVertex*);
  A_Err (*AEGP_CreateVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
  A_Err (*AEGP_DeleteVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
  A_Err (*AEGP_GetMaskOutlineNumFeathers)(AEGP_MaskOutlineValH, A_long*);
  A_Err (*AEGP_GetMaskOutlineFeatherInfo)(AEGP_MaskOutlineValH, AEGP_FeatherIndex, AEGP_MaskFeather*);
  A_Err (*AEGP_SetMaskOutlineFeatherInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, const AEGP_MaskFeather*);
  A_Err (*AEGP_CreateMaskOutlineFeather)(AEGP_MaskOutlineValH, const AEGP_MaskFeather*, AEGP_FeatherIndex*);
  A_Err (*AEGP_DeleteMaskOutlineFeather)(AEGP_MaskOutlineValH, AEGP_FeatherIndex);
};
typedef A_u_char AEGP_MaskFeatherInterp;
typedef A_u_char AEGP_MaskFeatherType;
struct AEGP_MaskFeather {
  A_long segment;
  PF_FpLong segment_sF;
  PF_FpLong radiusF;
  PF_FpShort ui_corner_angleF;
  PF_FpShort tensionF;
  AEGP_MaskFeatherInterp interp;
  AEGP_MaskFeatherType type_;
};
struct AEGP_MaskOutlineSuite2 {
  A_Err (*AEGP_IsMaskOutlineOpen)(AEGP_MaskOutlineValH, A_Boolean*);
  A_Err (*AEGP_SetMaskOutlineOpen)(AEGP_MaskOutlineValH, A_Boolean);
  A_Err (*AEGP_GetMaskOutlineNumSegments)(AEGP_MaskOutlineValH, A_long*);
  A_Err (*AEGP_GetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, AEGP_MaskVertex*);
  A_Err (*AEGP_SetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, const AEGP_MaskVertex*);
  A_Err (*AEGP_CreateVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
  A_Err (*AEGP_DeleteVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
};
struct AEGP_MaskOutlineSuite1 {
  A_Err (*AEGP_IsMaskOutlineOpen)(AEGP_MaskOutlineValH, A_Boolean*);
  A_Err (*AEGP_GetMaskOutlineNumSegments)(AEGP_MaskOutlineValH, A_long*);
  A_Err (*AEGP_GetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, AEGP_MaskVertex*);
  A_Err (*AEGP_SetMaskOutlineVertexInfo)(AEGP_MaskOutlineValH, AEGP_VertexIndex, const AEGP_MaskVertex*);
  A_Err (*AEGP_CreateVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
  A_Err (*AEGP_DeleteVertex)(AEGP_MaskOutlineValH, AEGP_VertexIndex);
};
typedef A_long AEGP_Command;
typedef A_LegacyEnumType AEGP_MenuID;
struct AEGP_CommandSuite1 {
  A_Err (*AEGP_GetUniqueCommand)(AEGP_Command*);
  A_Err (*AEGP_InsertMenuCommand)(AEGP_Command, const A_char*, AEGP_MenuID, A_long);
  A_Err (*AEGP_RemoveMenuCommand)(AEGP_Command);
  A_Err (*AEGP_SetMenuCommandName)(AEGP_Command, const A_char*);
  A_Err (*AEGP_EnableCommand)(AEGP_Command);
  A_Err (*AEGP_DisableCommand)(AEGP_Command);
  A_Err (*AEGP_CheckMarkMenuCommand)(AEGP_Command, A_Boolean);
  A_Err (*AEGP_DoCommand)(AEGP_Command);
};
typedef A_u_long AEGP_GetPathTypes;
struct AEGP_UtilitySuite6 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_ReportInfoUnicode)(AEGP_PluginID, const A_UTF16Char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_GetLastErrorMessage)(A_long, A_char*, A_Err*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
  A_Err (*AEGP_ShowHideAllFloaters)(A_Boolean);
  A_Err (*AEGP_PaintPalGetForeColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalGetBackColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetForeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetBackColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetFillColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetStrokeColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetFillColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetStrokeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalIsFillColorUIFrontmost)(A_Boolean*);
  A_Err (*AEGP_ConvertFpLongToHSFRatio)(A_FpLong, A_Ratio*);
  A_Err (*AEGP_ConvertHSFRatioToFpLong)(A_Ratio, A_FpLong*);
  A_Err (*AEGP_CauseIdleRoutinesToBeCalled)();
  A_Err (*AEGP_GetSuppressInteractiveUI)(A_Boolean*);
  A_Err (*AEGP_WriteToOSConsole)(const A_char*);
  A_Err (*AEGP_WriteToDebugLog)(const A_char*, const A_char*, const A_char*);
  A_Err (*AEGP_IsScriptingAvailable)(A_Boolean*);
  A_Err (*AEGP_ExecuteScript)(AEGP_PluginID, const A_char*, A_Boolean, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_HostIsActivated)(A_Boolean*);
  A_Err (*AEGP_GetPluginPlatformRef)(AEGP_PluginID, void**);
  A_Err (*AEGP_UpdateFontList)();
  A_Err (*AEGP_GetPluginPaths)(AEGP_PluginID, AEGP_GetPathTypes, AEGP_MemHandle*);
};
struct AEGP_ErrReportState {
  A_long reservedAL[12];
};
struct AEGP_UtilitySuite5 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_GetLastErrorMessage)(A_long, A_char*, A_Err*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
  A_Err (*AEGP_ShowHideAllFloaters)(A_Boolean);
  A_Err (*AEGP_PaintPalGetForeColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalGetBackColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetForeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetBackColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetFillColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetStrokeColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetFillColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetStrokeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalIsFillColorUIFrontmost)(A_Boolean*);
  A_Err (*AEGP_ConvertFpLongToHSFRatio)(A_FpLong, A_Ratio*);
  A_Err (*AEGP_ConvertHSFRatioToFpLong)(A_Ratio, A_FpLong*);
  A_Err (*AEGP_CauseIdleRoutinesToBeCalled)();
  A_Err (*AEGP_GetSuppressInteractiveUI)(A_Boolean*);
  A_Err (*AEGP_WriteToOSConsole)(const A_char*);
  A_Err (*AEGP_WriteToDebugLog)(const A_char*, const A_char*, const A_char*);
  A_Err (*AEGP_IsScriptingAvailable)(A_Boolean*);
  A_Err (*AEGP_ExecuteScript)(AEGP_PluginID, const A_char*, A_Boolean, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_HostIsActivated)(A_Boolean*);
  A_Err (*AEGP_GetPluginPlatformRef)(AEGP_PluginID, void**);
  A_Err (*AEGP_UpdateFontList)();
};
struct AEGP_UtilitySuite4 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_GetLastErrorMessage)(A_long, A_char*, A_Err*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
  A_Err (*AEGP_ShowHideAllFloaters)(A_Boolean);
  A_Err (*AEGP_PaintPalGetForeColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalGetBackColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetForeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetBackColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetFillColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetStrokeColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetFillColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetStrokeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalIsFillColorUIFrontmost)(A_Boolean*);
  A_Err (*AEGP_ConvertFpLongToHSFRatio)(A_FpLong, A_Ratio*);
  A_Err (*AEGP_ConvertHSFRatioToFpLong)(A_Ratio, A_FpLong*);
  A_Err (*AEGP_CauseIdleRoutinesToBeCalled)();
  A_Err (*AEGP_GetSuppressInteractiveUI)(A_Boolean*);
  A_Err (*AEGP_WriteToOSConsole)(const A_char*);
  A_Err (*AEGP_WriteToDebugLog)(const A_char*, const A_char*, const A_char*);
  A_Err (*AEGP_IsScriptingAvailable)(A_Boolean*);
  A_Err (*AEGP_ExecuteScript)(AEGP_PluginID, const A_char*, A_Boolean, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGP_HostIsActivated)(A_Boolean*);
  A_Err (*AEGP_GetPluginPlatformRef)(AEGP_PluginID, void**);
};
struct AEGP_UtilitySuite3 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
  A_Err (*AEGP_ShowHideAllFloaters)(A_Boolean);
  A_Err (*AEGP_PaintPalGetForeColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalGetBackColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetForeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetBackColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetFillColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetStrokeColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetFillColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetStrokeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalIsFillColorUIFrontmost)(A_Boolean*);
  A_Err (*AEGP_ConvertFpLongToHSFRatio)(A_FpLong, A_Ratio*);
  A_Err (*AEGP_ConvertHSFRatioToFpLong)(A_Ratio, A_FpLong*);
  A_Err (*AEGP_CauseIdleRoutinesToBeCalled)();
  A_Err (*AEGP_GetSuppressInteractiveUI)(A_Boolean*);
  A_Err (*AEGP_WriteToOSConsole)(const A_char*);
  A_Err (*AEGP_WriteToDebugLog)(const A_char*, const A_char*, const A_char*);
};
struct AEGP_UtilitySuite2 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
  A_Err (*AEGP_ShowHideAllFloaters)(A_Boolean);
  A_Err (*AEGP_PaintPalGetForeColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalGetBackColor)(AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetForeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_PaintPalSetBackColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetFillColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalGetStrokeColor)(A_Boolean*, AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetFillColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalSetStrokeColor)(const AEGP_ColorVal*);
  A_Err (*AEGP_CharPalIsFillColorUIFrontmost)(A_Boolean*);
};
struct AEGP_UtilitySuite1 {
  A_Err (*AEGP_ReportInfo)(AEGP_PluginID, const A_char*);
  A_Err (*AEGP_GetDriverPluginInitFuncVersion)(A_short*, A_short*);
  A_Err (*AEGP_GetDriverImplementationVersion)(A_short*, A_short*);
  A_Err (*AEGP_StartQuietErrors)(AEGP_ErrReportState*);
  A_Err (*AEGP_EndQuietErrors)(A_Boolean, AEGP_ErrReportState*);
  A_Err (*AEGP_StartUndoGroup)(const A_char*);
  A_Err (*AEGP_EndUndoGroup)();
  A_Err (*AEGP_RegisterWithAEGP)(AEGP_GlobalRefcon, const A_char*, AEGP_PluginID*);
  A_Err (*AEGP_GetMainHWND)(void*);
};
struct AEGP_MathSuite1 {
  A_Err (*AEGP_IdentityMatrix4)(A_Matrix4*);
  A_Err (*AEGP_MultiplyMatrix4)(const A_Matrix4*, const A_Matrix4*, A_Matrix4*);
  A_Err (*AEGP_Matrix3ToMatrix4)(const A_Matrix3*, A_Matrix4*);
  A_Err (*AEGP_MultiplyMatrix4by3)(const A_Matrix4*, const A_Matrix3*, A_Matrix4*);
  A_Err (*AEGP_MatrixDecompose4)(const A_Matrix4*, A_FloatPoint3*, A_FloatPoint3*, A_FloatPoint3*, A_FloatPoint3*);
};
struct A_Matrix3 {
  A_FpLong mat[3][3];
};
struct A_FloatPoint3 {
  A_FpLong x;
  A_FpLong y;
  A_FpLong z;
};
typedef PR_RenderContext** PR_RenderContextH;
typedef _PF_OpaqueBlendingTables* PF_EffectBlendingTables;
typedef _AEGP_World** AEGP_WorldH;
typedef _AEGP_ColorProfile* AEGP_ColorProfileP;
typedef _AEGP_ColorProfile* AEGP_ConstColorProfileP;
typedef _AEGP_Guid* AEGP_GuidP;
struct AEGP_ColorSettingsSuite6 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
  A_Err (*AEGP_DoesViewHaveColorSpaceXform)(AEGP_ItemViewP, A_Boolean*);
  A_Err (*AEGP_XformWorkingToViewColorSpace)(AEGP_ItemViewP, AEGP_WorldH, AEGP_WorldH);
  A_Err (*AEGP_GetNewWorkingSpaceColorProfile)(AEGP_PluginID, AEGP_CompH, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewColorProfileFromICCProfile)(AEGP_PluginID, A_long, const void*, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewICCProfileFromColorProfile)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_GetNewColorProfileDescription)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_DisposeColorProfile)(AEGP_ColorProfileP);
  A_Err (*AEGP_GetColorProfileApproximateGamma)(AEGP_ConstColorProfileP, A_FpShort*);
  A_Err (*AEGP_IsRGBColorProfile)(AEGP_ConstColorProfileP, A_Boolean*);
  A_Err (*AEGP_SetWorkingColorSpace)(AEGP_PluginID, AEGP_CompH, AEGP_ConstColorProfileP);
  A_Err (*AEGP_IsOCIOColorManagementUsed)(AEGP_PluginID, A_Boolean*);
  A_Err (*AEGP_GetOCIOConfigurationFile)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGP_GetOCIOConfigurationFilePath)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGPD_GetOCIOWorkingColorSpace)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGPD_GetOCIODisplayColorSpace)(AEGP_PluginID, AEGP_MemHandle*, AEGP_MemHandle*);
  A_Err (*AEGPD_IsColorSpaceAwareEffectsEnabled)(AEGP_PluginID, A_Boolean*);
  A_Err (*AEGPD_GetLUTInterpolationMethod)(AEGP_PluginID, A_u_short*);
  A_Err (*AEGPD_GetGraphicsWhiteLuminance)(AEGP_PluginID, A_u_short*);
  A_Err (*AEGPD_GetWorkingColorSpaceId)(AEGP_PluginID, AEGP_GuidP);
};
struct AEGP_ColorSettingsSuite1 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
};
struct AEGP_ColorSettingsSuite2 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
  A_Err (*AEGP_DoesViewHaveColorSpaceXform)(AEGP_ItemViewP, A_Boolean*);
  A_Err (*AEGP_XformWorkingToViewColorSpace)(AEGP_ItemViewP, AEGP_WorldH, AEGP_WorldH);
  A_Err (*AEGP_GetNewWorkingSpaceColorProfile)(AEGP_PluginID, AEGP_CompH, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewColorProfileFromICCProfile)(AEGP_PluginID, A_long, const void*, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewICCProfileFromColorProfile)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_GetNewColorProfileDescription)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_DisposeColorProfile)(AEGP_ColorProfileP);
  A_Err (*AEGP_GetColorProfileApproximateGamma)(AEGP_ConstColorProfileP, A_FpShort*);
  A_Err (*AEGP_IsRGBColorProfile)(AEGP_ConstColorProfileP, A_Boolean*);
};
struct AEGP_ColorSettingsSuite3 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
  A_Err (*AEGP_DoesViewHaveColorSpaceXform)(AEGP_ItemViewP, A_Boolean*);
  A_Err (*AEGP_XformWorkingToViewColorSpace)(AEGP_ItemViewP, AEGP_WorldH, AEGP_WorldH);
  A_Err (*AEGP_GetNewWorkingSpaceColorProfile)(AEGP_PluginID, AEGP_CompH, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewColorProfileFromICCProfile)(AEGP_PluginID, A_long, const void*, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewICCProfileFromColorProfile)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_GetNewColorProfileDescription)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_DisposeColorProfile)(AEGP_ColorProfileP);
  A_Err (*AEGP_GetColorProfileApproximateGamma)(AEGP_ConstColorProfileP, A_FpShort*);
  A_Err (*AEGP_IsRGBColorProfile)(AEGP_ConstColorProfileP, A_Boolean*);
  A_Err (*AEGP_SetWorkingColorSpace)(AEGP_PluginID, AEGP_CompH, AEGP_ConstColorProfileP);
};
struct AEGP_ColorSettingsSuite4 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
  A_Err (*AEGP_DoesViewHaveColorSpaceXform)(AEGP_ItemViewP, A_Boolean*);
  A_Err (*AEGP_XformWorkingToViewColorSpace)(AEGP_ItemViewP, AEGP_WorldH, AEGP_WorldH);
  A_Err (*AEGP_GetNewWorkingSpaceColorProfile)(AEGP_PluginID, AEGP_CompH, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewColorProfileFromICCProfile)(AEGP_PluginID, A_long, const void*, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewICCProfileFromColorProfile)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_GetNewColorProfileDescription)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_DisposeColorProfile)(AEGP_ColorProfileP);
  A_Err (*AEGP_GetColorProfileApproximateGamma)(AEGP_ConstColorProfileP, A_FpShort*);
  A_Err (*AEGP_IsRGBColorProfile)(AEGP_ConstColorProfileP, A_Boolean*);
  A_Err (*AEGP_SetWorkingColorSpace)(AEGP_PluginID, AEGP_CompH, AEGP_ConstColorProfileP);
  A_Err (*AEGP_IsOCIOColorManagementUsed)(AEGP_PluginID, A_Boolean*);
  A_Err (*AEGP_GetOCIOConfigurationFile)(AEGP_PluginID, AEGP_MemHandle*);
};
struct AEGP_ColorSettingsSuite5 {
  A_Err (*AEGP_GetBlendingTables)(PR_RenderContextH, PF_EffectBlendingTables*);
  A_Err (*AEGP_DoesViewHaveColorSpaceXform)(AEGP_ItemViewP, A_Boolean*);
  A_Err (*AEGP_XformWorkingToViewColorSpace)(AEGP_ItemViewP, AEGP_WorldH, AEGP_WorldH);
  A_Err (*AEGP_GetNewWorkingSpaceColorProfile)(AEGP_PluginID, AEGP_CompH, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewColorProfileFromICCProfile)(AEGP_PluginID, A_long, const void*, AEGP_ColorProfileP*);
  A_Err (*AEGP_GetNewICCProfileFromColorProfile)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_GetNewColorProfileDescription)(AEGP_PluginID, AEGP_ConstColorProfileP, AEGP_MemHandle*);
  A_Err (*AEGP_DisposeColorProfile)(AEGP_ColorProfileP);
  A_Err (*AEGP_GetColorProfileApproximateGamma)(AEGP_ConstColorProfileP, A_FpShort*);
  A_Err (*AEGP_IsRGBColorProfile)(AEGP_ConstColorProfileP, A_Boolean*);
  A_Err (*AEGP_SetWorkingColorSpace)(AEGP_PluginID, AEGP_CompH, AEGP_ConstColorProfileP);
  A_Err (*AEGP_IsOCIOColorManagementUsed)(AEGP_PluginID, A_Boolean*);
  A_Err (*AEGP_GetOCIOConfigurationFile)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGP_GetOCIOConfigurationFilePath)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGPD_GetOCIOWorkingColorSpace)(AEGP_PluginID, AEGP_MemHandle*);
  A_Err (*AEGPD_GetOCIODisplayColorSpace)(AEGP_PluginID, AEGP_MemHandle*, AEGP_MemHandle*);
};
typedef A_u_long AEGP_CameraType;
typedef A_long AEGP_FilmSizeUnits;
struct AEGP_CameraSuite2 {
  A_Err (*AEGP_GetCamera)(PR_RenderContextH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_GetCameraType)(AEGP_LayerH, AEGP_CameraType*);
  A_Err (*AEGP_GetDefaultCameraDistanceToImagePlane)(AEGP_CompH, A_FpLong*);
  A_Err (*AEGP_GetCameraFilmSize)(AEGP_LayerH, AEGP_FilmSizeUnits*, A_FpLong*);
  A_Err (*AEGP_SetCameraFilmSize)(AEGP_LayerH, AEGP_FilmSizeUnits, A_FpLong*);
};
struct AEGP_CameraSuite1 {
  A_Err (*AEGP_GetCamera)(PR_RenderContextH, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_GetCameraType)(AEGP_LayerH, AEGP_CameraType*);
  A_Err (*AEGP_GetDefaultCameraDistanceToImagePlane)(AEGP_CompH, A_FpLong*);
};
typedef A_u_long AEGP_LightType;
struct AEGP_LightSuite2 {
  A_Err (*AEGP_GetLightType)(AEGP_LayerH, AEGP_LightType*);
  A_Err (*AEGP_SetLightType)(AEGP_LayerH, AEGP_LightType);
};
struct AEGP_LightSuite3 {
  A_Err (*AEGP_GetLightType)(AEGP_LayerH, AEGP_LightType*);
  A_Err (*AEGP_SetLightType)(AEGP_LayerH, AEGP_LightType);
  A_Err (*AEGP_GetLightSource)(AEGP_LayerH, AEGP_LayerH*);
  A_Err (*AEGP_SetLightSource)(AEGP_LayerH, AEGP_LayerH);
};
struct AEGP_LightSuite1 {
  A_Err (*AEGP_GetLightType)(AEGP_LayerH, AEGP_LightType*);
};
struct AEGP_IterateSuite2 {
  A_Err (*AEGP_GetNumThreads)(A_long*);
  A_Err (*AEGP_IterateGeneric)(A_long, void*, A_Err (*)(void*, A_long, A_long, A_long));
};
struct AEGP_IterateSuite1 {
  A_Err (*AEGP_GetNumThreads)(A_long*);
  A_Err (*AEGP_IterateGeneric)(A_long, void*, A_Err (*)(void*, A_long, A_long, A_long));
};
struct AEGP_PFInterfaceSuite1 {
  A_Err (*AEGP_GetEffectLayer)(PF_ProgPtr, AEGP_LayerH*);
  A_Err (*AEGP_GetNewEffectForEffect)(AEGP_PluginID, PF_ProgPtr, AEGP_EffectRefH*);
  A_Err (*AEGP_ConvertEffectToCompTime)(PF_ProgPtr, A_long, A_u_long, A_Time*);
  A_Err (*AEGP_GetEffectCamera)(PF_ProgPtr, const A_Time*, AEGP_LayerH*);
  A_Err (*AEGP_GetEffectCameraMatrix)(PF_ProgPtr, const A_Time*, A_Matrix4*, A_FpLong*, A_short*, A_short*);
};
typedef A_long AEGP_PersistentType;
typedef _AEGP_PersistentBlob** AEGP_PersistentBlobH;
struct AEGP_PersistentDataSuite4 {
  A_Err (*AEGP_GetApplicationBlob)(AEGP_PersistentType, AEGP_PersistentBlobH*);
  A_Err (*AEGP_GetNumSections)(AEGP_PersistentBlobH, A_long*);
  A_Err (*AEGP_GetSectionKeyByIndex)(AEGP_PersistentBlobH, A_long, A_long, A_char*);
  A_Err (*AEGP_DoesKeyExist)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_Boolean*);
  A_Err (*AEGP_GetNumKeys)(AEGP_PersistentBlobH, const A_char*, A_long*);
  A_Err (*AEGP_GetValueKeyByIndex)(AEGP_PersistentBlobH, const A_char*, A_long, A_long, A_char*);
  A_Err (*AEGP_GetDataHandle)(AEGP_PluginID, AEGP_PersistentBlobH, const A_char*, const A_char*, AEGP_MemHandle, AEGP_MemHandle*);
  A_Err (*AEGP_GetData)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_u_long, const void*, void*);
  A_Err (*AEGP_GetString)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_char*, A_u_long, A_char*, A_u_long*);
  A_Err (*AEGP_GetLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_long, A_long*);
  A_Err (*AEGP_GetFpLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_FpLong, A_FpLong*);
  A_Err (*AEGP_GetTime)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_Time*, A_Time*);
  A_Err (*AEGP_GetARGB)(AEGP_PersistentBlobH, const A_char*, const A_char*, const PF_PixelFloat*, PF_PixelFloat*);
  A_Err (*AEGP_SetDataHandle)(AEGP_PersistentBlobH, const A_char*, const A_char*, AEGP_MemHandle);
  A_Err (*AEGP_SetData)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_u_long, const void*);
  A_Err (*AEGP_SetString)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_char*);
  A_Err (*AEGP_SetLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_long);
  A_Err (*AEGP_SetFpLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_FpLong);
  A_Err (*AEGP_SetTime)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_Time*);
  A_Err (*AEGP_SetARGB)(AEGP_PersistentBlobH, const A_char*, const A_char*, const PF_PixelFloat*);
  A_Err (*AEGP_DeleteEntry)(AEGP_PersistentBlobH, const A_char*, const A_char*);
  A_Err (*AEGP_GetPrefsDirectory)(AEGP_MemHandle*);
};
struct AEGP_PersistentDataSuite3 {
  A_Err (*AEGP_GetApplicationBlob)(AEGP_PersistentBlobH*);
  A_Err (*AEGP_GetNumSections)(AEGP_PersistentBlobH, A_long*);
  A_Err (*AEGP_GetSectionKeyByIndex)(AEGP_PersistentBlobH, A_long, A_long, A_char*);
  A_Err (*AEGP_DoesKeyExist)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_Boolean*);
  A_Err (*AEGP_GetNumKeys)(AEGP_PersistentBlobH, const A_char*, A_long*);
  A_Err (*AEGP_GetValueKeyByIndex)(AEGP_PersistentBlobH, const A_char*, A_long, A_long, A_char*);
  A_Err (*AEGP_GetDataHandle)(AEGP_PluginID, AEGP_PersistentBlobH, const A_char*, const A_char*, AEGP_MemHandle, AEGP_MemHandle*);
  A_Err (*AEGP_GetData)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_u_long, const void*, void*);
  A_Err (*AEGP_GetString)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_char*, A_u_long, A_char*, A_u_long*);
  A_Err (*AEGP_GetLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_long, A_long*);
  A_Err (*AEGP_GetFpLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_FpLong, A_FpLong*);
  A_Err (*AEGP_SetDataHandle)(AEGP_PersistentBlobH, const A_char*, const A_char*, AEGP_MemHandle);
  A_Err (*AEGP_SetData)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_u_long, const void*);
  A_Err (*AEGP_SetString)(AEGP_PersistentBlobH, const A_char*, const A_char*, const A_char*);
  A_Err (*AEGP_SetLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_long);
  A_Err (*AEGP_SetFpLong)(AEGP_PersistentBlobH, const A_char*, const A_char*, A_FpLong);
  A_Err (*AEGP_DeleteEntry)(AEGP_PersistentBlobH, const A_char*, const A_char*);
  A_Err (*AEGP_GetPrefsDirectory)(AEGP_MemHandle*);
};
typedef A_long AEGP_WorldType;
typedef _AEGP_PlatformWorld** AEGP_PlatformWorldH;
struct AEGP_WorldSuite3 {
  A_Err (*AEGP_New)(AEGP_PluginID, AEGP_WorldType, A_long, A_long, AEGP_WorldH*);
  A_Err (*AEGP_Dispose)(AEGP_WorldH);
  A_Err (*AEGP_GetType)(AEGP_WorldH, AEGP_WorldType*);
  A_Err (*AEGP_GetSize)(AEGP_WorldH, A_long*, A_long*);
  A_Err (*AEGP_GetRowBytes)(AEGP_WorldH, A_u_long*);
  A_Err (*AEGP_GetBaseAddr8)(AEGP_WorldH, PF_Pixel8**);
  A_Err (*AEGP_GetBaseAddr16)(AEGP_WorldH, PF_Pixel16**);
  A_Err (*AEGP_GetBaseAddr32)(AEGP_WorldH, PF_PixelFloat**);
  A_Err (*AEGP_FillOutPFEffectWorld)(AEGP_WorldH, PF_EffectWorld*);
  A_Err (*AEGP_FastBlur)(A_FpLong, PF_ModeFlags, PF_Quality, AEGP_WorldH);
  A_Err (*AEGP_NewPlatformWorld)(AEGP_PluginID, AEGP_WorldType, A_long, A_long, AEGP_PlatformWorldH*);
  A_Err (*AEGP_DisposePlatformWorld)(AEGP_PlatformWorldH);
  A_Err (*AEGP_NewReferenceFromPlatformWorld)(AEGP_PluginID, AEGP_PlatformWorldH, AEGP_WorldH*);
};
struct AEGP_WorldSuite2 {
  A_Err (*AEGP_New)(AEGP_PluginID, AEGP_WorldType, A_long, A_long, AEGP_WorldH*);
  A_Err (*AEGP_Dispose)(AEGP_WorldH);
  A_Err (*AEGP_GetType)(AEGP_WorldH, AEGP_WorldType*);
  A_Err (*AEGP_GetSize)(AEGP_WorldH, A_long*, A_long*);
  A_Err (*AEGP_GetRowBytes)(AEGP_WorldH, A_u_long*);
  A_Err (*AEGP_GetBaseAddr8)(AEGP_WorldH, PF_Pixel8**);
  A_Err (*AEGP_GetBaseAddr16)(AEGP_WorldH, PF_Pixel16**);
  A_Err (*AEGP_FillOutPFEffectWorld)(AEGP_WorldH, PF_EffectWorld*);
  A_Err (*AEGP_FastBlur)(A_FpLong, PF_ModeFlags, PF_Quality, AEGP_WorldH);
  A_Err (*AEGP_NewPlatformWorld)(AEGP_PluginID, AEGP_WorldType, A_long, A_long, AEGP_PlatformWorldH*);
  A_Err (*AEGP_DisposePlatformWorld)(AEGP_PlatformWorldH);
  A_Err (*AEGP_NewReferenceFromPlatformWorld)(AEGP_PluginID, AEGP_PlatformWorldH, AEGP_WorldH*);
};
struct AEGP_WorldSuite1 {
  A_Err (*AEGP_New)(AEGP_PluginID, AEGP_WorldType, A_long, A_long, AEGP_WorldH*);
  A_Err (*AEGP_Dispose)(AEGP_WorldH);
  A_Err (*AEGP_GetType)(AEGP_WorldH, AEGP_WorldType*);
  A_Err (*AEGP_GetSize)(AEGP_WorldH, A_long*, A_long*);
  A_Err (*AEGP_GetRowBytes)(AEGP_WorldH, A_u_long*);
  A_Err (*AEGP_GetBaseAddr8)(AEGP_WorldH, PF_Pixel8**);
  A_Err (*AEGP_GetBaseAddr16)(AEGP_WorldH, PF_Pixel16**);
  A_Err (*AEGP_FillOutPFEffectWorld)(AEGP_WorldH, PF_EffectWorld*);
  A_Err (*AEGP_FastBlur)(A_FpLong, PF_ModeFlags, PF_Quality, AEGP_WorldH);
};
typedef _AEGP_RenderOptions** AEGP_RenderOptionsH;
typedef A_long AEGP_MatteMode;
typedef A_char AEGP_ChannelOrder;
typedef A_char AEGP_ItemQuality;
struct AEGP_RenderOptionsSuite4 {
  A_Err (*AEGP_NewFromItem)(AEGP_PluginID, AEGP_ItemH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_RenderOptionsH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_RenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetFieldRender)(AEGP_RenderOptionsH, PF_Field);
  A_Err (*AEGP_GetFieldRender)(AEGP_RenderOptionsH, PF_Field*);
  A_Err (*AEGP_SetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_RenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_RenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetRegionOfInterest)(AEGP_RenderOptionsH, const A_LRect*);
  A_Err (*AEGP_GetRegionOfInterest)(AEGP_RenderOptionsH, A_LRect*);
  A_Err (*AEGP_SetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode*);
  A_Err (*AEGP_SetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder);
  A_Err (*AEGP_GetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder*);
  A_Err (*AEGP_GetRenderGuideLayers)(AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_SetRenderGuideLayers)(AEGP_RenderOptionsH, A_Boolean);
  A_Err (*AEGP_GetRenderQuality)(AEGP_RenderOptionsH, AEGP_ItemQuality*);
  A_Err (*AEGP_SetRenderQuality)(AEGP_RenderOptionsH, AEGP_ItemQuality);
};
struct A_LRect {
  A_long left;
  A_long top;
  A_long right;
  A_long bottom;
};
struct AEGP_RenderOptionsSuite3 {
  A_Err (*AEGP_NewFromItem)(AEGP_PluginID, AEGP_ItemH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_RenderOptionsH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_RenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetFieldRender)(AEGP_RenderOptionsH, PF_Field);
  A_Err (*AEGP_GetFieldRender)(AEGP_RenderOptionsH, PF_Field*);
  A_Err (*AEGP_SetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_RenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_RenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetRegionOfInterest)(AEGP_RenderOptionsH, const A_LRect*);
  A_Err (*AEGP_GetRegionOfInterest)(AEGP_RenderOptionsH, A_LRect*);
  A_Err (*AEGP_SetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode*);
  A_Err (*AEGP_SetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder);
  A_Err (*AEGP_GetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder*);
  A_Err (*AEGP_GetRenderGuideLayers)(AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_SetRenderGuideLayers)(AEGP_RenderOptionsH, A_Boolean);
};
struct AEGP_RenderOptionsSuite2 {
  A_Err (*AEGP_NewFromItem)(AEGP_PluginID, AEGP_ItemH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_RenderOptionsH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_RenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetFieldRender)(AEGP_RenderOptionsH, PF_Field);
  A_Err (*AEGP_GetFieldRender)(AEGP_RenderOptionsH, PF_Field*);
  A_Err (*AEGP_SetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_RenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_RenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetRegionOfInterest)(AEGP_RenderOptionsH, const A_LRect*);
  A_Err (*AEGP_GetRegionOfInterest)(AEGP_RenderOptionsH, A_LRect*);
  A_Err (*AEGP_SetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode*);
  A_Err (*AEGP_SetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder);
  A_Err (*AEGP_GetChannelOrder)(AEGP_RenderOptionsH, AEGP_ChannelOrder*);
};
struct AEGP_RenderOptionsSuite1 {
  A_Err (*AEGP_NewFromItem)(AEGP_PluginID, AEGP_ItemH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_RenderOptionsH, AEGP_RenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_RenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_RenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_RenderOptionsH, A_Time*);
  A_Err (*AEGP_SetFieldRender)(AEGP_RenderOptionsH, PF_Field);
  A_Err (*AEGP_GetFieldRender)(AEGP_RenderOptionsH, PF_Field*);
  A_Err (*AEGP_SetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_RenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_RenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_RenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetRegionOfInterest)(AEGP_RenderOptionsH, const A_LRect*);
  A_Err (*AEGP_GetRegionOfInterest)(AEGP_RenderOptionsH, A_LRect*);
  A_Err (*AEGP_SetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_RenderOptionsH, AEGP_MatteMode*);
};
typedef _AEGP_LayerRenderOptions** AEGP_LayerRenderOptionsH;
struct AEGP_LayerRenderOptionsSuite2 {
  A_Err (*AEGP_NewFromLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_NewFromUpstreamOfEffect)(AEGP_PluginID, AEGP_EffectRefH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_NewFromDownstreamOfEffect)(AEGP_PluginID, AEGP_EffectRefH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_LayerRenderOptionsH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_LayerRenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_LayerRenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_LayerRenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_LayerRenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_LayerRenderOptionsH, A_Time*);
  A_Err (*AEGP_SetWorldType)(AEGP_LayerRenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_LayerRenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_LayerRenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_LayerRenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetMatteMode)(AEGP_LayerRenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_LayerRenderOptionsH, AEGP_MatteMode*);
};
struct AEGP_LayerRenderOptionsSuite1 {
  A_Err (*AEGP_NewFromLayer)(AEGP_PluginID, AEGP_LayerH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_NewFromUpstreamOfEffect)(AEGP_PluginID, AEGP_EffectRefH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_Duplicate)(AEGP_PluginID, AEGP_LayerRenderOptionsH, AEGP_LayerRenderOptionsH*);
  A_Err (*AEGP_Dispose)(AEGP_LayerRenderOptionsH);
  A_Err (*AEGP_SetTime)(AEGP_LayerRenderOptionsH, A_Time);
  A_Err (*AEGP_GetTime)(AEGP_LayerRenderOptionsH, A_Time*);
  A_Err (*AEGP_SetTimeStep)(AEGP_LayerRenderOptionsH, A_Time);
  A_Err (*AEGP_GetTimeStep)(AEGP_LayerRenderOptionsH, A_Time*);
  A_Err (*AEGP_SetWorldType)(AEGP_LayerRenderOptionsH, AEGP_WorldType);
  A_Err (*AEGP_GetWorldType)(AEGP_LayerRenderOptionsH, AEGP_WorldType*);
  A_Err (*AEGP_SetDownsampleFactor)(AEGP_LayerRenderOptionsH, A_short, A_short);
  A_Err (*AEGP_GetDownsampleFactor)(AEGP_LayerRenderOptionsH, A_short*, A_short*);
  A_Err (*AEGP_SetMatteMode)(AEGP_LayerRenderOptionsH, AEGP_MatteMode);
  A_Err (*AEGP_GetMatteMode)(AEGP_LayerRenderOptionsH, AEGP_MatteMode*);
};
typedef A_Err (*AEGP_RenderSuiteCheckForCancel)(void*, A_Boolean*);
typedef _AEGP_CancelRefcon* AEGP_CancelRefcon;
typedef _AEGP_FrameReceipt** AEGP_FrameReceiptH;
typedef A_u_longlong AEGP_AsyncRequestId;
typedef _AEGP_AsyncFrameRequestRefcon* AEGP_AsyncFrameRequestRefcon;
typedef A_Err (*AEGP_AsyncFrameReadyCallback)(AEGP_AsyncRequestId, A_Boolean, A_Err, AEGP_FrameReceiptH, AEGP_AsyncFrameRequestRefcon);
typedef _AEGP_TimeStamp AEGP_TimeStamp;
struct AEGP_RenderSuite5 {
  A_Err (*AEGP_RenderAndCheckoutFrame)(AEGP_RenderOptionsH, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_RenderAndCheckoutLayerFrame)(AEGP_LayerRenderOptionsH, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_RenderAndCheckoutLayerFrame_Async)(AEGP_LayerRenderOptionsH, AEGP_AsyncFrameReadyCallback, AEGP_AsyncFrameRequestRefcon, AEGP_AsyncRequestId*);
  A_Err (*AEGP_CancelAsyncRequest)(AEGP_AsyncRequestId);
  A_Err (*AEGP_CheckinFrame)(AEGP_FrameReceiptH);
  A_Err (*AEGP_GetReceiptWorld)(AEGP_FrameReceiptH, AEGP_WorldH*);
  A_Err (*AEGP_GetRenderedRegion)(AEGP_FrameReceiptH, A_LRect*);
  A_Err (*AEGP_IsRenderedFrameSufficient)(AEGP_RenderOptionsH, AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_SoundDataH*);
  A_Err (*AEGP_GetCurrentTimestamp)(AEGP_TimeStamp*);
  A_Err (*AEGP_HasItemChangedSinceTimestamp)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_IsItemWorthwhileToRender)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_CheckinRenderedFrame)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_u_long, AEGP_PlatformWorldH);
  A_Err (*AEGP_GetReceiptGuid)(AEGP_FrameReceiptH, AEGP_MemHandle*);
};
struct _AEGP_TimeStamp {
  A_char a[4];
};
struct AEGP_RenderSuite1 {
  A_Err (*AEGP_RenderAndCheckoutFrame)(AEGP_RenderOptionsH, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_CheckinFrame)(AEGP_FrameReceiptH);
  A_Err (*AEGP_GetReceiptWorld)(AEGP_FrameReceiptH, AEGP_WorldH*);
  A_Err (*AEGP_GetRenderedRegion)(AEGP_FrameReceiptH, A_LRect*);
  A_Err (*AEGP_IsRenderedFrameSufficient)(AEGP_RenderOptionsH, AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_SoundDataH*);
};
typedef A_Err (*AEGP_RenderSuiteCheckForCancelv1)(void*, A_Boolean*);
struct AEGP_RenderSuite2 {
  A_Err (*AEGP_RenderAndCheckoutFrame)(AEGP_RenderOptionsH, AEGP_RenderSuiteCheckForCancelv1, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_CheckinFrame)(AEGP_FrameReceiptH);
  A_Err (*AEGP_GetReceiptWorld)(AEGP_FrameReceiptH, AEGP_WorldH*);
  A_Err (*AEGP_GetRenderedRegion)(AEGP_FrameReceiptH, A_LRect*);
  A_Err (*AEGP_IsRenderedFrameSufficient)(AEGP_RenderOptionsH, AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_SoundDataH*);
  A_Err (*AEGP_GetCurrentTimestamp)(AEGP_TimeStamp*);
  A_Err (*AEGP_HasItemChangedSinceTimestamp)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_IsItemWorthwhileToRender)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_CheckinRenderedFrame)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_u_long, AEGP_PlatformWorldH);
};
struct AEGP_RenderSuite3 {
  A_Err (*AEGP_RenderAndCheckoutFrame)(AEGP_RenderOptionsH, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_CheckinFrame)(AEGP_FrameReceiptH);
  A_Err (*AEGP_GetReceiptWorld)(AEGP_FrameReceiptH, AEGP_WorldH*);
  A_Err (*AEGP_GetRenderedRegion)(AEGP_FrameReceiptH, A_LRect*);
  A_Err (*AEGP_IsRenderedFrameSufficient)(AEGP_RenderOptionsH, AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_SoundDataH*);
  A_Err (*AEGP_GetCurrentTimestamp)(AEGP_TimeStamp*);
  A_Err (*AEGP_HasItemChangedSinceTimestamp)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_IsItemWorthwhileToRender)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_CheckinRenderedFrame)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_u_long, AEGP_PlatformWorldH);
  A_Err (*AEGP_GetReceiptGuid)(AEGP_FrameReceiptH, AEGP_MemHandle*);
};
struct AEGP_RenderSuite4 {
  A_Err (*AEGP_RenderAndCheckoutFrame)(AEGP_RenderOptionsH, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_RenderAndCheckoutLayerFrame)(AEGP_LayerRenderOptionsH, A_Boolean, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_FrameReceiptH*);
  A_Err (*AEGP_CheckinFrame)(AEGP_FrameReceiptH);
  A_Err (*AEGP_GetReceiptWorld)(AEGP_FrameReceiptH, AEGP_WorldH*);
  A_Err (*AEGP_GetRenderedRegion)(AEGP_FrameReceiptH, A_LRect*);
  A_Err (*AEGP_IsRenderedFrameSufficient)(AEGP_RenderOptionsH, AEGP_RenderOptionsH, A_Boolean*);
  A_Err (*AEGP_RenderNewItemSoundData)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_SoundDataFormat*, AEGP_RenderSuiteCheckForCancel, AEGP_CancelRefcon, AEGP_SoundDataH*);
  A_Err (*AEGP_GetCurrentTimestamp)(AEGP_TimeStamp*);
  A_Err (*AEGP_HasItemChangedSinceTimestamp)(AEGP_ItemH, const A_Time*, const A_Time*, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_IsItemWorthwhileToRender)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_Boolean*);
  A_Err (*AEGP_CheckinRenderedFrame)(AEGP_RenderOptionsH, const AEGP_TimeStamp*, A_u_long, AEGP_PlatformWorldH);
  A_Err (*AEGP_GetReceiptGuid)(AEGP_FrameReceiptH, AEGP_MemHandle*);
};
typedef const void* PF_ConstPtr;
typedef const PF_ConstPtr* PF_ConstHandle;
struct PF_EffectSequenceDataSuite1 {
  PF_Err (*PF_GetConstSequenceData)(PF_ProgPtr, PF_ConstHandle*);
};
typedef const char* AEGP_CCComputeClassIdP;
typedef void* AEGP_CCComputeOptionsRefconP;
typedef void* AEGP_CCCheckoutReceiptP;
typedef void* AEGP_CCComputeValueRefconP;
struct AEGP_ComputeCacheSuite1 {
  A_Err (*AEGP_ClassRegister)(AEGP_CCComputeClassIdP, const AEGP_ComputeCacheCallbacks*);
  A_Err (*AEGP_ClassUnregister)(AEGP_CCComputeClassIdP);
  A_Err (*AEGP_ComputeIfNeededAndCheckout)(AEGP_CCComputeClassIdP, AEGP_CCComputeOptionsRefconP, bool, AEGP_CCCheckoutReceiptP*);
  A_Err (*AEGP_CheckoutCached)(AEGP_CCComputeClassIdP, AEGP_CCComputeOptionsRefconP, AEGP_CCCheckoutReceiptP*);
  A_Err (*AEGP_GetReceiptComputeValue)(AEGP_CCCheckoutReceiptP, AEGP_CCComputeValueRefconP*);
  A_Err (*AEGP_CheckinComputeReceipt)(AEGP_CCCheckoutReceiptP);
};
typedef AEGP_GUID AEGP_CCComputeKey;
typedef AEGP_CCComputeKey* AEGP_CCComputeKeyP;
struct AEGP_ComputeCacheCallbacks {
  A_Err (*generate_key)(AEGP_CCComputeOptionsRefconP, AEGP_CCComputeKeyP);
  A_Err (*compute)(AEGP_CCComputeOptionsRefconP, AEGP_CCComputeValueRefconP*);
  size_t (*approx_size_value)(AEGP_CCComputeValueRefconP);
  void (*delete_compute_value)(AEGP_CCComputeValueRefconP);
};
struct AEGP_GUID {
  A_long bytes[4];
};
struct AEGP_HashSuite1 {
  A_Err (*AEGP_CreateHashFromPtr)(A_u_longlong, const void*, AEGP_GUID*);
  A_Err (*AEGP_HashMixInPtr)(A_u_longlong, const void*, AEGP_GUID*);
};
