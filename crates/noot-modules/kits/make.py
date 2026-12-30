# Makes the file of one kit of the drum machine from the sounds as they were downloaded.
#
#   python3 make.py KIT < LIST
#
# Each line of LIST is the name of a piece and the path of its sound file. The script writes
# KIT.ogg, with every piece one after the other, and KIT.txt, with the name of each piece and
# how many frames long it is. It needs ffmpeg and numpy.
import subprocess, sys
import numpy as np

RATE = 44100
# The silence between two pieces, in frames, so that the packing of one does not reach the next.
GAP = 2048
# The longest that a piece can be, in seconds.
MOST = 2.5
QUALITY = '7'

kit, parts, lengths = sys.argv[1], [], []
for line in sys.stdin:
    piece, source = line.split()
    command = ['ffmpeg', '-nostdin', '-v', 'error', '-i', source, '-ac', '1', '-ar', str(RATE), '-f', 'f32le', '-']
    x = np.frombuffer(subprocess.run(command, check=True, capture_output=True).stdout, dtype='<f4').astype(np.float64)
    peak = np.abs(x).max()
    # From just before the first frame that is over 1 % of the peak, to the last that is over 0.1 %.
    start = max(0, np.nonzero(np.abs(x) > 0.01 * peak)[0][0] - 4)
    end = min(np.nonzero(np.abs(x) > 0.001 * peak)[0][-1] + 1, start + int(MOST * RATE))
    x = x[start:end].copy()
    # The end fades out: over a twentieth of the sound, at least 2 ms and at most 300 ms.
    fade = int(min(max(0.05 * len(x), 0.002 * RATE), 0.3 * RATE, len(x)))
    x[len(x) - fade:] *= np.linspace(1.0, 0.0, fade)
    # Every piece is as loud as it can be with 1 dB to spare.
    x *= 0.89 / np.abs(x).max()
    parts += [x, np.zeros(GAP)]
    lengths.append(f'{piece} {len(x)}\n')
sound = np.concatenate(parts).astype('<f4').tobytes()
command = ['ffmpeg', '-nostdin', '-v', 'error', '-y', '-f', 'f32le', '-ar', str(RATE), '-ac', '1', '-i', '-']
subprocess.run(command + ['-c:a', 'libvorbis', '-q:a', QUALITY, '-map_metadata', '-1', '-bitexact', kit + '.ogg'], input=sound, check=True)
open(kit + '.txt', 'w').writelines(lengths)
