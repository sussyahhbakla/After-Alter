"""heard.py FILE.wav: is it 440 Hz, and how many breaks (more than 2 ms of silence) are inside the sound"""
import sys, wave, struct
w = wave.open(sys.argv[1]); n, ch, r = w.getnframes(), w.getnchannels(), w.getframerate()
raw = w.readframes(n); n = len(raw) // (2 * ch)
s = [struct.unpack_from('<h', raw, i * 2 * ch)[0] for i in range(n)]
loud = [i for i, v in enumerate(s) if abs(v) > 300]
if not loud: print("silence for", n / r, "s"); sys.exit()
a, b = loud[0], loud[-1]; breaks = [(p, q) for p, q in zip(loud, loud[1:]) if q - p > r * 0.002]
up = sum(1 for i in range(a, b) if s[i] < 0 <= s[i + 1])
quiet = sum(q - p for p, q in breaks) / r
print(f"sound from {a/r:.2f} to {b/r:.2f} s, loudest {max(map(abs, s))}, {up/((b-a)/r-quiet):.1f} Hz, {len(breaks)} breaks of together {quiet*1000:.0f} ms; first: {[(round((p-a)/r,2), round((q-p)/r*1000)) for p, q in breaks[:8]]}")
