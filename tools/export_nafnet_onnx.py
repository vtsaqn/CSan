#!/usr/bin/env python3
"""Xuất NAFNet (megvii-research/NAFNet) sang ONNX để app CSan chạy bằng tract.

Chạy trên MÁY TÍNH, không cần clone repo NAFNet và không cần cài basicsr: kiến trúc được định nghĩa sẵn trong script này,
còn cấu hình (width, số khối mỗi tầng) được ĐỌC TỪ CHÍNH TỆP TRỌNG SỐ nên không phụ thuộc trí nhớ về file cấu hình.

Cần:  pip install torch onnx numpy          (tuỳ chọn: pip install onnxruntime onnxsim; PyTorch mới có thể cần thêm onnxscript)
Dùng:
    python3 export_nafnet_onnx.py --weights NAFNet-SIDD-width32.pth  --out nafnet_denoise.onnx
    python3 export_nafnet_onnx.py --weights NAFNet-GoPro-width32.pth --out nafnet_deblur.onnx
Chép hai tệp .onnx vào thư mục `models` cạnh config.txt của app:
    adb push nafnet_denoise.onnx /sdcard/Android/data/zanq.fun.csar/files/models/
    adb push nafnet_deblur.onnx  /sdcard/Android/data/zanq.fun.csar/files/models/
Đầu vào cố định 1x3xTxT (T=256, phải khớp hằng TILE trong src/nafnet.rs), RGB, giá trị 0..1.
"""
import argparse
import re

import torch
import torch.nn as nn


class LayerNorm2d(nn.Module):
    """LayerNorm theo kênh bằng phép toán thường (bản gốc dùng autograd.Function tuỳ biến, không xuất ONNX được)."""

    def __init__(self, channels, eps=1e-6):
        super().__init__()
        self.weight = nn.Parameter(torch.ones(channels))
        self.bias = nn.Parameter(torch.zeros(channels))
        self.eps = eps

    def forward(self, x):
        mu = x.mean(1, keepdim=True)
        var = (x - mu).pow(2).mean(1, keepdim=True)
        y = (x - mu) / (var + self.eps).sqrt()
        return self.weight.view(1, -1, 1, 1) * y + self.bias.view(1, -1, 1, 1)


class SimpleGate(nn.Module):
    def forward(self, x):
        x1, x2 = x.chunk(2, dim=1)
        return x1 * x2


class NAFBlock(nn.Module):
    def __init__(self, c, dw_expand=2, ffn_expand=2):
        super().__init__()
        dw = c * dw_expand
        self.conv1 = nn.Conv2d(c, dw, 1, 1, 0, bias=True)
        self.conv2 = nn.Conv2d(dw, dw, 3, 1, 1, groups=dw, bias=True)
        self.conv3 = nn.Conv2d(dw // 2, c, 1, 1, 0, bias=True)
        self.sca = nn.Sequential(nn.AdaptiveAvgPool2d(1), nn.Conv2d(dw // 2, dw // 2, 1, 1, 0, bias=True))
        self.sg = SimpleGate()
        ffn = ffn_expand * c
        self.conv4 = nn.Conv2d(c, ffn, 1, 1, 0, bias=True)
        self.conv5 = nn.Conv2d(ffn // 2, c, 1, 1, 0, bias=True)
        self.norm1 = LayerNorm2d(c)
        self.norm2 = LayerNorm2d(c)
        self.beta = nn.Parameter(torch.zeros((1, c, 1, 1)))
        self.gamma = nn.Parameter(torch.zeros((1, c, 1, 1)))

    def forward(self, inp):
        x = self.norm1(inp)
        x = self.conv1(x)
        x = self.conv2(x)
        x = self.sg(x)
        x = x * self.sca(x)
        x = self.conv3(x)
        y = inp + x * self.beta
        x = self.conv4(self.norm2(y))
        x = self.sg(x)
        x = self.conv5(x)
        return y + x * self.gamma


class NAFNet(nn.Module):
    def __init__(self, img_channel=3, width=32, middle_blk_num=1, enc_blk_nums=(), dec_blk_nums=()):
        super().__init__()
        self.intro = nn.Conv2d(img_channel, width, 3, 1, 1, bias=True)
        self.ending = nn.Conv2d(width, img_channel, 3, 1, 1, bias=True)
        self.encoders = nn.ModuleList()
        self.decoders = nn.ModuleList()
        self.middle_blks = nn.Sequential()
        self.ups = nn.ModuleList()
        self.downs = nn.ModuleList()
        chan = width
        for num in enc_blk_nums:
            self.encoders.append(nn.Sequential(*[NAFBlock(chan) for _ in range(num)]))
            self.downs.append(nn.Conv2d(chan, 2 * chan, 2, 2))
            chan *= 2
        self.middle_blks = nn.Sequential(*[NAFBlock(chan) for _ in range(middle_blk_num)])
        for num in dec_blk_nums:
            self.ups.append(nn.Sequential(nn.Conv2d(chan, chan * 2, 1, bias=False), nn.PixelShuffle(2)))
            chan //= 2
            self.decoders.append(nn.Sequential(*[NAFBlock(chan) for _ in range(num)]))
        self.padder_size = 2 ** len(self.encoders)

    def forward(self, inp):
        # kích thước đầu vào cố định và là bội của 16 nên không cần đệm
        x = self.intro(inp)
        encs = []
        for enc, down in zip(self.encoders, self.downs):
            x = enc(x)
            encs.append(x)
            x = down(x)
        x = self.middle_blks(x)
        for dec, up, skip in zip(self.decoders, self.ups, encs[::-1]):
            x = up(x)
            x = x + skip
            x = dec(x)
        x = self.ending(x)
        return x + inp


def infer_config(sd):
    """Đọc cấu hình mạng từ tên/kích thước tham số trong tệp trọng số."""

    def stages(prefix):
        idx = {}
        for k in sd:
            m = re.match(r"%s\.(\d+)\.(\d+)\." % prefix, k)
            if m:
                idx.setdefault(int(m.group(1)), set()).add(int(m.group(2)))
        return [len(idx[i]) for i in sorted(idx)]

    mid = {int(m.group(1)) for k in sd for m in [re.match(r"middle_blks\.(\d+)\.", k)] if m}
    w = sd["intro.weight"]
    return dict(img_channel=int(w.shape[1]), width=int(w.shape[0]), middle_blk_num=len(mid),
                enc_blk_nums=stages("encoders"), dec_blk_nums=stages("decoders"))


def load_state(path):
    try:
        ckpt = torch.load(path, map_location="cpu")
    except Exception:  # torch >= 2.6 mặc định weights_only=True; tệp này chỉ chứa tensor nên thử lại cũng an toàn
        ckpt = torch.load(path, map_location="cpu", weights_only=False)
    sd = ckpt["params"] if isinstance(ckpt, dict) and "params" in ckpt else ckpt
    return {re.sub(r"^module\.", "", k): v for k, v in sd.items()}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--weights", required=True, help="tệp .pth chính thức")
    ap.add_argument("--out", required=True)
    ap.add_argument("--tile", type=int, default=256, help="phải bằng TILE trong src/nafnet.rs (bội của 16)")
    ap.add_argument("--opset", type=int, default=13)
    ap.add_argument("--lite", action="store_true",
                    help="tiết kiệm RAM (cho điện thoại): 1 luồng, bỏ bước kiểm tra onnxruntime và rút gọn onnxsim")
    a = ap.parse_args()

    if a.lite:
        torch.set_num_threads(1)
    sd = load_state(a.weights)
    cfg = infer_config(sd)
    print("cấu hình đọc được từ trọng số:", cfg)
    model = NAFNet(**cfg)
    model.load_state_dict(sd, strict=True)
    model.eval()
    print("số tham số: %.2f M" % (sum(p.numel() for p in model.parameters()) / 1e6))

    dummy = torch.rand(1, 3, a.tile, a.tile)
    ref = None
    if not a.lite:
        with torch.no_grad():
            ref = model(dummy)
    # Ưu tiên bộ xuất cũ (opset 13, tract đọc chắc chắn). PyTorch mới mặc định dùng bộ xuất mới cần `onnxscript`.
    try:
        torch.onnx.export(model, dummy, a.out, opset_version=a.opset, input_names=["input"],
                          output_names=["output"], do_constant_folding=True, dynamo=False)
    except Exception as e:
        print("Bộ xuất cũ lỗi (%s: %s) → thử bộ xuất mới (cần: pip install onnxscript)" % (type(e).__name__, e))
        torch.onnx.export(model, (dummy,), a.out, input_names=["input"], output_names=["output"], dynamo=True)
    if a.lite:
        print("xong (chế độ --lite, chưa kiểm tra/rút gọn):", a.out)
        return
    try:  # kiểm tra: kết quả ONNX phải khớp PyTorch
        import numpy as np
        import onnxruntime as ort
        out = ort.InferenceSession(a.out).run(None, {"input": dummy.numpy()})[0]
        print("sai khác tối đa ONNX vs PyTorch:", float(np.abs(out - ref.numpy()).max()))
    except ImportError:
        print("(bỏ qua kiểm tra: chưa cài onnxruntime)")
    try:
        import onnx
        from onnxsim import simplify
        m, ok = simplify(onnx.load(a.out))
        if ok:
            onnx.save(m, a.out)
            print("đã rút gọn đồ thị bằng onnxsim")
    except ImportError:
        pass
    print("xong:", a.out)


if __name__ == "__main__":
    main()
