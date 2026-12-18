"""FireMarkdown Windows GUI 交互驱动（纯标准库 ctypes，无第三方依赖）。

能力：查找窗口、窗口矩形、屏幕截图(BMP)、鼠标点击/右键、键盘输入、
像素区域差异比较。供 ui_interaction_test.py 调用。

用法示例：
    from gui_driver import GuiDriver
    g = GuiDriver("烈火Markdown / FireMarkdown")
    g.wait_window()
    g.click(50, 55)
    g.shot("after_click.bmp")
"""
import ctypes
import ctypes.wintypes as wt
import struct
import time

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32
kernel32 = ctypes.windll.kernel32

try:
    user32.SetProcessDPIAware()
except Exception:
    pass

SRCCOPY = 0x00CC0020
MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP = 0x0002, 0x0004
MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP = 0x0008, 0x0010
KEYEVENTF_KEYUP = 0x0002


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wt.DWORD), ("biWidth", wt.LONG), ("biHeight", wt.LONG),
        ("biPlanes", wt.WORD), ("biBitCount", wt.WORD), ("biCompression", wt.DWORD),
        ("biSizeImage", wt.DWORD), ("biXPelsPerMeter", wt.LONG),
        ("biYPelsPerMeter", wt.LONG), ("biClrUsed", wt.DWORD),
        ("biClrImportant", wt.DWORD),
    ]


class GuiDriver:
    def __init__(self, title="烈火Markdown / FireMarkdown"):
        self.title = title
        self.hwnd = None

    # ---------- 窗口 ----------
    def find_window(self):
        self.hwnd = user32.FindWindowW(None, self.title)
        return self.hwnd or None

    def wait_window(self, timeout=15):
        end = time.time() + timeout
        while time.time() < end:
            if self.find_window():
                time.sleep(0.6)  # 等首帧渲染
                return True
            time.sleep(0.3)
        return False

    def rect(self):
        r = wt.RECT()
        if self.hwnd and user32.GetWindowRect(self.hwnd, ctypes.byref(r)):
            return (r.left, r.top, r.right, r.bottom)
        return None

    def foreground(self):
        return bool(self.hwnd and user32.GetForegroundWindow() == self.hwnd)

    def activate(self):
        if self.hwnd:
            user32.ShowWindow(self.hwnd, 9)  # SW_RESTORE
            user32.SetForegroundWindow(self.hwnd)
            time.sleep(0.3)

    # ---------- 输入 ----------
    def click(self, x, y, right=False, delay=0.35):
        user32.SetCursorPos(int(x), int(y))
        time.sleep(0.08)
        if right:
            user32.mouse_event(MOUSEEVENTF_RIGHTDOWN, 0, 0, 0, 0)
            user32.mouse_event(MOUSEEVENTF_RIGHTUP, 0, 0, 0, 0)
        else:
            user32.mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0)
            user32.mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0)
        time.sleep(delay)

    def key(self, vk, ctrl=False):
        def scan(v):
            return user32.MapVirtualKeyW(v, 0) & 0xFF

        if ctrl:
            user32.keybd_event(0x11, scan(0x11), 0, 0)  # VK_CONTROL
            time.sleep(0.15)
        user32.keybd_event(vk, scan(vk), 0, 0)
        time.sleep(0.12)
        user32.keybd_event(vk, scan(vk), KEYEVENTF_KEYUP, 0)
        if ctrl:
            time.sleep(0.05)
            user32.keybd_event(0x11, scan(0x11), KEYEVENTF_KEYUP, 0)
        time.sleep(0.3)

    # ---------- 截图 ----------
    def grab(self, rect=None):
        """返回 (w, h, bytes)：32bpp BGRA，自下而上。"""
        if rect is None:
            x, y = 0, 0
            w, h = user32.GetSystemMetrics(0), user32.GetSystemMetrics(1)
        else:
            x, y, w, h = rect
            w, h = max(1, w), max(1, h)
        hdc = user32.GetDC(0)
        memdc = gdi32.CreateCompatibleDC(hdc)
        bmp = gdi32.CreateCompatibleBitmap(hdc, w, h)
        gdi32.SelectObject(memdc, bmp)
        gdi32.BitBlt(memdc, 0, 0, w, h, hdc, x, y, SRCCOPY)
        bi = BITMAPINFOHEADER()
        bi.biSize = 40
        bi.biWidth, bi.biHeight = w, h
        bi.biPlanes, bi.biBitCount, bi.biCompression = 1, 32, 0
        buf = ctypes.create_string_buffer(w * h * 4)
        gdi32.GetDIBits(memdc, bmp, 0, h, buf, ctypes.byref(bi), 0)
        gdi32.DeleteObject(bmp)
        gdi32.DeleteDC(memdc)
        user32.ReleaseDC(0, hdc)
        return w, h, buf.raw

    def shot(self, path, rect=None):
        w, h, px = self.grab(rect)
        fh = struct.pack("<2sIHHI", b"BM", 14 + 40 + len(px), 0, 0, 14 + 40)
        bi = struct.pack("<IiiHHIIiiII", 40, w, h, 1, 32, 0, len(px), 0, 0, 0, 0)
        with open(path, "wb") as f:
            f.write(fh + bi + px)
        return path

    def shot_png(self, path, rect=None, scale=1):
        """写 PNG（RGB、无滤波），可按整数倍降采样，便于查看。"""
        import zlib
        w, h, px = self.grab(rect)
        sw, sh = max(1, w // scale), max(1, h // scale)
        rows = []
        for sy in range(sh):
            y = h - 1 - sy * scale  # DIB 自下而上 → PNG 自上而下
            row = bytearray()
            base = y * w * 4
            for sx in range(sw):
                i = base + sx * scale * 4
                b, g, r = px[i], px[i + 1], px[i + 2]
                row += bytes((r, g, b))
            rows.append(b"\x00" + bytes(row))
        raw = b"".join(rows)

        def chunk(tag, payload):
            c = struct.pack(">I", len(payload)) + tag + payload
            return c + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

        png = b"\x89PNG\r\n\x1a\n"
        png += chunk(b"IHDR", struct.pack(">IIBBBBB", sw, sh, 8, 2, 0, 0, 0))
        png += chunk(b"IDAT", zlib.compress(raw, 6))
        png += chunk(b"IEND", b"")
        with open(path, "wb") as f:
            f.write(png)
        return path

    def pixels(self, rect=None):
        return self.grab(rect)

    @staticmethod
    def region_diff(a, b, threshold=18):
        """比较两个 (w,h,bytes) 截图的像素差异比例 (0..1)。"""
        wa, ha, pa = a
        wb, hb, pb = b
        if (wa, ha) != (wb, hb):
            return 1.0
        step = 4 * 3  # 每 3 像素抽样一次
        changed = total = 0
        for i in range(0, len(pa) - 3, step):
            total += 1
            if abs(pa[i] - pb[i]) + abs(pa[i + 1] - pb[i + 1]) + abs(pa[i + 2] - pb[i + 2]) > threshold:
                changed += 1
        return changed / max(1, total)

    @staticmethod
    def count_non_bg(data, rect=None):
        """统计区域内非纯白/非纯黑像素比例，用于判断是否有内容绘制。"""
        w, h, px = data
        x0, y0, x1, y1 = rect or (0, 0, w, h)
        n = colored = 0
        for y in range(y0, min(y1, h)):
            row = y * w * 4
            for x in range(x0, min(x1, w)):
                i = row + x * 4
                b, g, r = px[i], px[i + 1], px[i + 2]
                n += 1
                if not (r > 245 and g > 245 and b > 245) and not (r < 12 and g < 12 and b < 12):
                    colored += 1
        return colored / max(1, n)


if __name__ == "__main__":
    g = GuiDriver()
    print("找到窗口:", bool(g.wait_window()))
    print("窗口矩形:", g.rect())
    if g.rect():
        g.shot("tmp/gui_screen.bmp", g.rect())
        print("截图: tmp/gui_screen.bmp")
