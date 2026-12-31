import sys
sys.argv = ['x', '/home/user/tmp/bae-now', '/home/user/wt/aa/target/check/eyes.aep', '/home/user/tmp/keys/out']
exec(open('/home/user/wt/aa/tools/linux/tests/window_check.py').read().split('\ntry:\n')[0])
strips = []
def strip(name):
    f = out / f'{len(strips):02}.png'
    subprocess.run(['import', '-window', 'root', '-crop', '1600x74+0+0', '+repage', str(f)], env=env)
    subprocess.run(['convert', str(f), '-gravity', 'East', '-fill', 'yellow', '-pointsize', '22', '-annotate', '+20+0', name, str(f)])
    strips.append(str(f))
def run(src):
    try: return asked.tool('script_run', source=src)
    except Exception as e: return repr(e)[:300]
try:
    window = ''
    def there():
        global window
        window = (do('search', '--onlyvisible', '--pid', program.pid) or '').split('\n')[0]
        return window or program.poll() is not None
    until(there, 90)
    do('windowsize', window, 1600, 1000, 'windowmove', window, 0, 0, 'windowfocus', window)
    until(lambda: len(layers()) == 4, 60); time.sleep(2)
    key('Return'); time.sleep(.5)
    print(run('''var c = app.project.items.addComp("keys", 1280, 720, 1, 5, 25);
      var s = c.layers.addSolid([0.2,0.5,1], "box", 300, 300, 1); s.threeDLayer = true;
      var cam = c.layers.addCamera("cam", [640,360]); c.openInViewer(); s.selected = true; cam.selected = false; String(app.project.toolType)'''))
    time.sleep(2); shot('scene'); strip('start')
    def tool(): return run('String(app.project.toolType)')
    for k in ['1', '2', '3', 'shift+1', 'shift+1', 'shift+2', 'shift+2', 'shift+3', 'shift+3', 'v', 'h', 'z', 'w', 'q', 'q', 'g', 'ctrl+t', 'ctrl+t', 'ctrl+b', 'alt+w', 'ctrl+p', 'y', 'v', 'c', 'c', 'v']:
        key(k); time.sleep(.6); strip(k); print(k, '->', tool(), flush=True)
    for k in ['4', '5', '6', 'ctrl+shift+1']:
        key(k); time.sleep(.8); shot('gizmo-' + k.replace('+', '_'))
finally:
    program.terminate()
    try: program.wait(10)
    except subprocess.TimeoutExpired: program.kill()
    manager.terminate(); screen.terminate()
subprocess.run(['convert', *strips, '-append', '/home/user/tmp/keys/strips.png'])
subprocess.run('cd /home/user/tmp/keys/out && for f in gizmo-*.png; do convert $f -crop 760x430+420+110 +repage -resize 50% -fill yellow -pointsize 18 -gravity NorthWest -annotate +6+4 "${f%.png}" c-$f; done; montage c-gizmo-*.png -tile 2x -geometry +4+4 ../gizmos.png', shell=True)
