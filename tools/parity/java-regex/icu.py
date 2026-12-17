"""Runs patterns through the host ICU regular expression engine (uregex)."""

import ctypes
import ctypes.util
import re


class _ParseError(ctypes.Structure):
    _fields_ = [
        ("line", ctypes.c_int32),
        ("offset", ctypes.c_int32),
        ("pre", ctypes.c_uint16 * 16),
        ("post", ctypes.c_uint16 * 16),
    ]


def load():
    """Returns (library, version suffix) of the host ICU i18n library."""
    name = ctypes.util.find_library("icui18n")
    if name is None:
        raise SystemExit("ICU (libicui18n) is not installed")
    version = re.search(r"\.so\.(\d+)", name)
    if version is None:
        raise SystemExit("cannot read the ICU version from " + name)
    return ctypes.CDLL(name), version.group(1)


class Icu:
    """Compiles with no flags, as the application does, and searches."""

    def __init__(self):
        self.library, self.version = load()
        self.open = self._symbol("uregex_open", ctypes.c_void_p, [
            ctypes.c_char_p, ctypes.c_int32, ctypes.c_uint32,
            ctypes.POINTER(_ParseError), ctypes.POINTER(ctypes.c_int)])
        self.set_text = self._symbol("uregex_setText", None, [
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int32,
            ctypes.POINTER(ctypes.c_int)])
        self.find = self._symbol("uregex_find", ctypes.c_byte, [
            ctypes.c_void_p, ctypes.c_int32, ctypes.POINTER(ctypes.c_int)])
        self.close = self._symbol("uregex_close", None, [ctypes.c_void_p])

    def _symbol(self, name, result, arguments):
        function = getattr(self.library, "%s_%s" % (name, self.version))
        function.restype = result
        function.argtypes = arguments
        return function

    def outcome(self, pattern, text):
        """M, N or E, like Oracle.java."""
        status = ctypes.c_int(0)
        units = pattern.encode("utf-16-le")
        regex = self.open(units, len(units) // 2, 0, ctypes.byref(_ParseError()), ctypes.byref(status))
        if status.value > 0:
            return "E"
        try:
            units = text.encode("utf-16-le")
            self.set_text(regex, units, len(units) // 2, ctypes.byref(status))
            found = self.find(regex, -1, ctypes.byref(status))
        finally:
            self.close(regex)
        if status.value > 0:
            return "E"
        return "M" if found else "N"
