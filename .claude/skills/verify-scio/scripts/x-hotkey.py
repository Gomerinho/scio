#!/usr/bin/env python3
import ctypes
import sys

KEYSYMS = {"alt": b"Alt_L", "shift": b"Shift_L", "control": b"Control_L", "ctrl": b"Control_L", "super": b"Super_L"}

x11 = ctypes.CDLL("libX11.so.6")
xtst = ctypes.CDLL("libXtst.so.6")
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XStringToKeysym.restype = ctypes.c_ulong
x11.XKeysymToKeycode.argtypes = [ctypes.c_void_p, ctypes.c_ulong]
x11.XFlush.argtypes = [ctypes.c_void_p]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
xtst.XTestFakeKeyEvent.argtypes = [ctypes.c_void_p, ctypes.c_uint, ctypes.c_int, ctypes.c_ulong]

display = x11.XOpenDisplay(None)
if not display:
    sys.exit("DISPLAY injoignable")

codes = []
for part in sys.argv[1].split("+"):
    name = KEYSYMS.get(part.lower(), part.encode())
    code = x11.XKeysymToKeycode(display, x11.XStringToKeysym(name))
    if code == 0:
        sys.exit(f"touche inconnue : {part}")
    codes.append(code)

for code in codes:
    xtst.XTestFakeKeyEvent(display, code, 1, 20)
for code in reversed(codes):
    xtst.XTestFakeKeyEvent(display, code, 0, 20)
x11.XSync(display, 0)
