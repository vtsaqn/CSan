# Lịch sử cập nhật
Phiên bản ghi theo ngày cập nhật: `DDMM.YY` (14/11/2026 → `1411.26`).

## 0101.27 — 01/01/2027
- **Chế độ chân dung** (chip "CHÂN DUNG" ở hàng chế độ; dùng được cùng ẢNH và LIVE):
  - **Phát hiện người:** đọc khuôn mặt (và mắt, miệng nếu máy hỗ trợ chế độ FULL) từ kết quả từng khung xem trước của camera (`src/cam.rs`: `on_preview_done`, thẻ STATISTICS_FACE_*). Khung mặt vàng, mắt xanh, miệng đỏ hiện trên xem trước. Máy không hỗ trợ/không trả khuôn mặt thì xem trước như thường và ảnh lưu như ảnh thường ("không thấy người").
  - **Khoá AF/AE vào người:** vùng lấy nét/đo sáng đặt giữa hai mắt (hoặc tâm mặt lớn nhất), cập nhật tối đa 4 lần/giây, bỏ qua dịch nhỏ; mất người >1,2 s thì trả về tự động; chạm lấy nét thủ công được ưu tiên 4 s.
  - **Xem trước có phông mờ:** ảnh thu nhỏ + làm mờ (texture nhỏ phóng lên) làm phông; người nét là lưới elip mép mềm quanh mỗi khuôn mặt vẽ đè lên, không cần shader riêng. Bỏ qua motion blur giả và HDR/gộp loạt khi đang ở chân dung.
  - **Zoom tối đa 3x** (chip và pinch). Luồng camera cố định 4:3 (chưa kể tỉ lệ cắt cuối cùng theo cài đặt) để ánh xạ khuôn mặt chính xác.
  - **Nút khẩu độ** `ƒ/2.0` ở hàng zoom: bấm thì thanh kéo trượt ra (animation), trái f/1.4 (mờ nhất) → phải f/16 (gần như không mờ), thang log, lưu `pf`.
  - **Sau khi chụp:** ghi lại khuôn mặt lúc bấm; khi JPEG về, làm mờ phông theo khẩu độ (`src/portrait.rs`: mặt nạ elip đầu+vai+thân trên, mờ Gauss ở 1/4 độ phân giải, ghép theo mặt nạ) ở luồng nền rồi mã hoá lại JPEG chất lượng 95, giữ nguyên EXIF. Live Photo: chỉ ảnh tĩnh được làm mờ phông, clip giữ nguyên. RAW (DNG) không bị làm mờ.
  - Giới hạn: mặt nạ là elip suy ra từ khuôn mặt, không phải tách người thật; tóc xoã, tay giơ ngoài elip, đồ cầm trên tay sẽ bị mờ lẫn phông. Chưa có mô hình tách người.

## 1312.26 — 13/12/2026
- **Ảnh Live có hai kiểu** (Cài đặt → "Kiểu ảnh Live"; đổi được ngay, không cần mở lại camera):
  - "1,5 s trước + 1,5 s sau" (mặc định, như trước): ảnh chính nằm giữa clip ~3 s, phải giữ máy thêm ~1,5 s sau khi bấm.
  - "3 s trước lúc bấm": clip gồm 3 s ngay trước lúc chụp và kết thúc ở ảnh chính; không cần giữ máy sau khi bấm nên clip xong nhanh hơn (chỉ chờ khung mới nhất vượt mốc chụp ~0,06 s thay vì ~1,7 s). Cần camera đã mở ≥3 s để đủ khung trước, nếu ít hơn thì clip ngắn hơn tương ứng.
  - Kiểu được ghi nhận lúc bấm nên đổi cài đặt giữa chừng không ảnh hưởng ảnh đang xử lý. Chụp liên tiếp, ổn định video Live và flash Live đều dùng được ở cả hai kiểu (flash Live kiểu "3 s trước" chỉ giữ đèn thêm ~0,4 s sau khi chụp; clip sẽ chứa cả đoạn bật đèn đo sáng).

## 0812.26 — 08/12/2026
- **Motion blur giả cho xem trước** (Cài đặt → "Motion blur giả (xem trước)": Tắt / Nhẹ / Vừa / Mạnh; mặc định Tắt):
  - Luồng camera ước lượng chuyển động toàn khung (dịch tịnh tiến) từ Y ở 1/2 độ phân giải bằng tìm SAD hai mức (`src/pmotion.rs`), chỉ chạy khi bật; vector đổi sang hệ toạ độ ảnh xem trước (đã xoay/lật).
  - Giao diện làm mượt vector rồi vẽ lại ảnh xem trước 2–9 lần lệch dọc theo hướng chuyển động; GPU trộn alpha (lớp i có độ đục 1/(i+1) nên là trung bình đều), CPU không tốn thêm. Biên lấy mẫu kẹp theo mép nên không có viền đen. Chiều dài mờ = hệ số (0,5 / 1 / 1,6) × chuyển động mỗi khung, tối đa 80 điểm ảnh, dưới ~2 điểm ảnh màn hình thì không mờ.
  - Chỉ ảnh xem trước: ảnh chụp và video không đổi. Chỉ bù chuyển động của cả khung (rung/lia máy); vật chuyển động riêng trên nền đứng yên không bị mờ thêm. Xoay camera quanh trục ngắm và zoom không được mô hình hoá.

## 0612.26 — 06/12/2026
- **Chụp thêm ảnh RAW (DNG)** (Cài đặt → Ảnh → "Chụp thêm ảnh RAW (DNG) — chế độ Ảnh"; đổi cài đặt này sẽ mở lại camera):
  - Thêm luồng RAW_SENSOR (RAW16) vào phiên camera chế độ Ảnh. Một lần bấm chụp một yêu cầu duy nhất lấy JPEG + RAW cùng một lần phơi sáng; JPEG lưu như thường, RAW ghi thêm `IMG_<mốc>.dng` cùng tên gốc với JPEG.
  - NDK không có `DngCreator` nên tự dựng DNG (`src/dng.rs`): TIFF một IFD, CFA 16 bit không nén, mức đen/trắng, ma trận màu (ColorMatrix1/CameraCalibration1/ForwardMatrix1), cân bằng trắng lúc chụp (AsShotNeutral), hướng ảnh, hãng/mẫu máy. Thiếu thông tin thì dùng giá trị mặc định (ma trận sRGB D65, trắng 1,1,1).
  - Máy không hỗ trợ RAW hoặc không cho ghép RAW cùng xem trước + JPEG: tự bỏ luồng RAW và mở lại phiên, vẫn chụp JPEG bình thường; Cài đặt hiện trạng thái.
  - Chỉ chế độ Ảnh thường (kể cả có flash). HDR, gộp loạt, Live, video không tạo RAW. AI NAFNet không áp dụng cho RAW.
  - Chưa có: ảnh xem trước nhúng trong DNG, bản đồ bóng mờ ống kính (GainMap), vùng hoạt động (ActiveArea), hồ sơ nhiễu.
  - Xuất qua MediaStore với `image/x-adobe-dng`.

## 0212.26.3 — 02/12/2026
- **Ổn định video Live Photo và video quay trên máy** (`src/vstab.rs`), dùng lại thuật toán của plugin CSar Stab (`stab-plugin/src/stab.rs`: ước lượng dịch chuyển toàn cục theo kim tự tháp SAD, dịch + phóng khung song tuyến) nhúng thẳng vào app chính — không cần plugin đang chạy.
  - Khác bản phát trực tiếp: biết trước cả clip nên làm mượt đường đi camera hai chiều (lọc Gauss ~0,25 s, không nhân quả) → không bị trễ hội tụ ở các khung đầu.
  - Quy trình MP4 → MP4: giải mã (lượt 1: ước lượng chuyển động) → làm mượt → giải mã lần 2 + dịch/phóng + mã hóa lại → ghép cùng track âm thanh gốc (sao chép mẫu, không mã hóa lại). Mốc thời gian từng khung giữ nguyên nên ảnh chính vẫn ở đúng giữa clip.
  - Cài đặt: "Ổn định video ảnh Live (trên máy)" (tự động sau khi chụp, ghép lại Live Photo), "Ổn định video quay (trên máy)", nút "Ổn định ảnh Live đã chụp…" (nhập lại ảnh Live trong DCIM/Csan → tách video → ổn định → ghép → xuất `<tên>_stab.jpg`, tệp gốc giữ nguyên). "Tỉ lệ khung ổn định %" quyết định mức phóng để giấu viền.
  - Mọi lỗi → giữ nguyên clip/video gốc. Chạy ở luồng nền ưu tiên thấp.
  - `motion::split_motion_photo` tách Live Photo (OPlus VideoLength, Google Item:Length/MicroVideoOffset, hoặc tìm hộp `ftyp`).

## 0212.26.2 — 02/12/2026
- **Gỡ "Chất lượng xem trước" thích ứng** (bản trước): hạ độ phân giải xem trước không hết lag nên đưa xem trước về bình thường (luôn đầy đủ), bỏ cài đặt tương ứng.
- **Lag lúc vừa mở app (lần đầu nặng, các lần sau nhẹ hơn)**: camera được mở ngay trên luồng giao diện nên mọi thứ đứng hình suốt lúc HAL camera, bộ mã hóa Live và âm thanh khởi tạo (lần đầu nguội mất lâu nhất). Nay mở camera trên luồng nền; giao diện vẫn chạy trong lúc mở. Đổi cấu hình giữa chừng thì bỏ camera vừa mở và mở lại; đổi camera trước/sau trong lúc đang mở bị bỏ qua.
- **Xử lý sau khi chụp chạy nền, ưu tiên thấp**: luồng lưu ảnh/Live/HDR/gộp loạt/AI hạ độ ưu tiên (nice 10) để không tranh CPU với camera và giao diện; xử lý AI lùi ~1,5 s sau lúc bấm chụp. (Phần ghép clip Live vốn đã chạy sau ~1,9 s kể từ lúc bấm.)
- Bảng hiệu năng thêm "lệnh chụp N ms" (thời gian lệnh chụp Live chặn luồng giao diện) để xác định khung đơ lúc bấm chụp 13 MP đến từ app hay từ phần cứng.

## 0212.26 — 02/12/2026
- **Flash cho ảnh Live** (trước đây không hoạt động): nhánh chụp Live thoát sớm, không bao giờ tới logic flash. Nay Live dùng cùng chuỗi đo sáng như ảnh thường nhưng giữ đèn sáng liên tục:
  bật đèn 1,5 s (AF/WB/ISO/tốc độ hội tụ) → khoá AE/AWB/AF → chụp Live (đèn vẫn sáng) → giữ đèn thêm ~1,9 s tới hết phần sau của clip → tắt đèn, nhả khoá.
  Không dùng kiểu "tắt 0,25 s rồi bắn 0,1 s" cho Live vì clip 3 s sẽ chứa cả cảnh đèn tắt/bật giữa chừng. Trong lúc chạy chuỗi flash, bấm chụp tiếp bị bỏ qua (chụp liên tiếp Live chỉ áp dụng khi không dùng flash).
- **Giảm giật/lag — chất lượng xem trước thích ứng** (Cài đặt → "Chất lượng xem trước": Tự động / Cao / Thấp):
  khi chuyển ảnh xem trước > 22 ms/khung hoặc vẽ giao diện > 14 ms/khung liên tục ~2 giây, tự giảm độ phân giải xem trước còn 1/2 mỗi chiều (nhẹ hơn ~4 lần: chuyển YUV→RGB, bộ nhớ, tải texture lên GPU); êm trở lại (<4 ms và <5 ms) ~10 giây thì tăng lại. Ảnh chụp và video không bị ảnh hưởng. "Cao" luôn đầy đủ, "Thấp" luôn giảm.
- Bảng hiệu năng thêm hệ số xem trước hiện tại ("xem trước 1/N").

## 0112.26.3 — 01/12/2026
- **Đổi cơ chế flash** (chế độ Flash Tự động/Bật, ảnh thường): bấm chụp →
  1. bật đèn 1,5 s để máy tự lấy nét, cân bằng trắng, ISO, tốc độ;
  2. khoá AE/AWB/AF rồi tắt đèn 0,25 s;
  3. bật đèn 0,1 s và chụp cùng lúc (khung chụp mang `FLASH_MODE=TORCH` nên đèn sáng đồng bộ với phơi sáng), rồi tắt đèn và nhả khoá.
  - Việc khoá AE/AWB/AF là bổ sung để ảnh không bị cháy sáng: nếu không khoá, trong 0,25 s đèn tắt máy sẽ tăng phơi sáng cho cảnh tối rồi bị đèn bắn thêm vào.
  - Hẹn giờ: đếm ngược xong mới bắt đầu chuỗi flash. Bấm chụp lần nữa trong lúc đang chạy chuỗi thì báo "Đang chụp flash…" và bỏ qua. Nếu đang bật đèn pin thủ công thì chụp thẳng như trước.
  - Các mốc thời gian là hằng số `FLASH_PRE_MS` / `FLASH_DARK_MS` / `FLASH_PULSE_MS` trong `src/lib.rs`.
  - Hàm mới `Camera::af_lock` / `af_unlock`.

## 0112.26.2 — 01/12/2026
- **Ảnh Live cho phép chụp liên tiếp**: bấm chụp tiếp khi ảnh trước chưa xử lý xong. Trước đây lần bấm sau ghi đè lần chờ trước nên mất ảnh trước và có thể gán nhầm ảnh với clip.
  - Hàng đợi tối đa 4 ảnh Live đang xử lý cùng lúc (vượt thì báo "Đang xử lý các ảnh Live trước, đợi một chút…" và bỏ qua lần bấm đó); ảnh JPEG, mốc cảm biến và clip đều ghép theo đúng thứ tự bấm.
  - Mỗi ảnh có clip riêng đối xứng quanh mốc của nó (các clip có thể chồng nhau về thời gian khi bấm sát nhau); bộ đệm vòng 6 s đủ cho các lần bấm cách nhau tới vài giây.
  - Đếm số lần chờ mốc thời gian cảm biến thay vì cờ bật/tắt (chụp liên tiếp cần nhiều mốc); lệnh chụp lỗi thì huỷ đúng lần đánh dấu đó để không lệch mốc các lần sau.

## 0112.26 — 01/12/2026
- **Ảnh Live: khung chính nằm đúng GIỮA clip (1,5 s trước + 1,5 s sau)**:
  - Trước đây mốc giữa clip lấy từ khung mới nhất của bộ mã hóa video lúc bấm nút, trong khi ảnh JPEG thật được chụp muộn hơn (độ trễ bộ mã hóa + độ trễ chụp JPEG) nên ảnh chính lệch khỏi giữa clip. Nay lấy đúng mốc thời gian cảm biến (`SENSOR_TIMESTAMP`) của ảnh JPEG làm tâm; nếu máy không trả mốc này hoặc mốc lệch bất thường thì dùng lại cách cũ.
  - Phần sau ảnh chính cắt bằng đúng phần trước (clip bắt đầu ở khung chủ đạo gần nhất mốc −1,5 s nên mỗi bên ≈1,5 s, tổng ≈3 s, sai số vài chục đến ~125 ms mỗi bên do chu kỳ khung chủ đạo 0,25 s).
  - Chờ đủ ~1,7 s sau mốc mới dựng clip (trước là 1,5 s).
- **Độ phân giải ảnh "12MP" chỉ ra ~7MP (cả ảnh thường lẫn Live)**: mức tối đa trước đây chặn ở 12,6 MP nên kích thước 13 MP (4160x3120 = 13,0 MP, rất phổ biến) bị loại và app rơi xuống cỡ ~7–8 MP. Nay mức tối đa chặn ở 20 MP. Đổi nhãn thành "Tối đa (≤ 20 MP)".
  - Chip trên màn hình chụp hiện megapixel THẬT của ảnh đang chụp; Cài đặt hiện kích thước đang dùng và kích thước lớn nhất máy báo cho tỉ lệ đang chọn (để kiểm chứng nếu vẫn thấp).

## 2811.26.2 — 28/11/2026
- **Sửa lag sau bản tối ưu trước** (hoàn tác hai thay đổi đổi nhịp lập lịch mà tác giả gốc chưa từng dùng, nghi là nguyên nhân):
  - Giao diện lại `request_repaint()` mỗi khung như bản gốc (vẽ theo nhịp quét màn hình). Bản trước chuyển sang vẽ theo sự kiện camera + nhịp 33 ms làm giao diện chỉ ~30 fps, cảm giác trễ.
  - Chuyển YUV→RGB chạy ngay trên luồng của callback, không tạo luồng mới mỗi khung (2 luồng có thể rơi vào nhân nhỏ và tranh CPU với giao diện). Giữ duyệt theo ô 32x32 và thống kê lấy mẫu thưa.
  - Giữ: giới hạn tần suất zoom, độ trễ chế độ đêm tự động, huỷ khoá AF + trả vùng đo sáng sau 4 giây.
  - Thêm "Hiện thông số hiệu năng" (Cài đặt): cam fps, ms chuyển ảnh, UI fps, ms vẽ mỗi khung — để lần sau tìm nút thắt bằng số liệu thay vì đoán.
- **AI khử nhiễu / khử nhòe NAFNet chạy trên máy** (Cài đặt → AI; `src/nafnet.rs`, suy luận ONNX bằng `tract`, thuần Rust):
  - Mô hình là tệp ngoài trong `models/` cạnh `config.txt` (`nafnet_denoise.onnx`, `nafnet_deblur.onnx`), xuất bằng `tools/export_nafnet_onnx.py` từ trọng số NAFNet chính thức (SIDD-width32, GoPro-width32).
  - Ảnh thu nhỏ (≤1024/1536/2048 px cạnh dài), chạy theo ô 256x256 chồng 16 px trộn mép, rồi chuyển phần dư về ảnh gốc để giữ chi tiết độ phân giải đầy đủ. Chạy sau khi chụp trong luồng lưu, có báo tiến độ; thiếu mô hình/lỗi → lưu ảnh chưa xử lý.
  - Áp dụng cho ảnh thường, HDR và gộp loạt (ảnh Live động chưa áp dụng).
- Gỡ đường gửi ảnh lên server khử nhiễu/làm nét (`pden`, `psharp`, `send`, `server::photo_process`). Ổn định video qua server giữ nguyên.
- Thêm phụ thuộc `tract-onnx` 0.21 (lần build đầu sẽ lâu hơn, APK nặng thêm vài MB).

## 2811.26 — 28/11/2026
- Thêm "Gộp loạt (giảm nhiễu)" (Cài đặt: Tắt / Tự động khi cảnh tối / Bật) — bước đầu của xử lý ảnh kiểu HDR+, thuật toán tự viết (`src/burst.rs`):
  - Chụp loạt 5 ảnh liên tiếp, khoá phơi sáng và cân bằng trắng để các khung giống nhau.
  - Chọn khung nét nhất làm khung gốc; căn chỉnh các khung còn lại theo khối 16x16 trên kim tự tháp 4 mức (có điểm ảnh con ở mức mịn nhất), tối đa lệch ~45 điểm ảnh.
  - Gộp có trọng số: điểm lệch quá mức nhiễu ước lượng (vật chuyển động, căn sai) bị loại thay vì tạo bóng ma.
  - Lỗi bất kỳ → tự lưu ảnh ở giữa loạt. Chưa có tone mapping HDR+ và chưa có mô hình AI (NAFNet) — các bước sau.
- Callback JPEG lấy lần lượt từng ảnh đang chờ (`acquireNextImage`) thay vì `acquireLatestImage`: trước đây ảnh về dồn có thể bị bỏ (ảnh hưởng cả chụp HDR 3 ảnh).
- Sửa số phiên bản: bản trước đặt `26.11.27-1` sai quy ước `bump.sh` (lần đầu trong ngày không có hậu tố).

## 2711.26.1 — 27/11/2026
- Sửa giật/lag xem trước và vòng tự động lấy nét/phơi sáng/cân bằng trắng bị trễ:
  - Chuyển YUV→RGB: duyệt theo ô 32x32 (trước đây khi xoay 90° đọc nguồn theo cột, trượt cache liên tục), chạy 2 luồng (trước đây `nth = 1` dù chú thích nói song song), thống kê độ sáng chuyển sang lấy mẫu thưa 1/16 trên mặt phẳng Y thay vì kiểm tra từng điểm ảnh. Callback giữ ImageReader ngắn hơn nên camera không bị giảm tốc.
  - Giao diện không còn `request_repaint()` vô điều kiện mỗi khung (vẽ lại 60/120 lần/giây dù không có gì đổi): luồng camera tự yêu cầu vẽ khi có khung mới, chỉ vẽ liên tục khi zoom/vòng lấy nét/cài đặt đang mở, còn lại nhịp nền 33 ms.
  - Zoom: mỗi bước làm mượt trước đây gọi một `setRepeatingRequest` (binder, chặn luồng UI) mỗi khung hình; giờ tối đa ~30 lần/giây (giá trị cuối vẫn được áp dụng) và bỏ qua khi zoom không đổi.
  - Chế độ đêm tự động: thêm độ trễ (bật khi luma < 70, tắt khi > 120). Trước đây bật/tắt luân phiên mỗi 0,6 giây (EV ±1,5 làm phơi sáng nhấp nháy + dựng lại request liên tục).
  - Chạm lấy nét: huỷ khoá AF cũ trước khi quét (AF_TRIGGER_CANCEL rồi START) và sau 4 giây tự bỏ vùng AF/AE + huỷ khoá để AF liên tục chạy lại. Trước đây vùng AF/AE và khoá AF giữ mãi sau lần chạm đầu.

## 2711.26 — 27/11/2026
- Livestream: bỏ thanh trượt bitrate. Chỉ còn ô nhập tay (100–100000 kbps) trong Cài đặt → Livestream; nút bitrate ở hàng tuỳ chọn giờ chỉ mở Cài đặt. Giá trị đặt là **mức trần**: bộ mã hóa chạy CBR cố định kèm `max-bitrate`, và luồng phát đo mỗi giây, nếu vượt thì tự hạ mục tiêu của bộ mã hóa, dưới mức thì nâng lại (không quá mức đã đặt). Số kbps hiện trên hình là kbps video.
- Livestream: thêm chọn tỉ lệ khung hình 16:9, 9:16, 4:3, 3:4, 1:1, 3:2, 2:3 (Cài đặt → Livestream và nút ở hàng tuỳ chọn). Khung camera được cắt giữa đúng tỉ lệ rồi xoay/co về kích thước ra; xem trước cũng cắt đúng khung đang phát. Thay cho mục "Hướng stream" (cũ: Dọc = 9:16, Ngang = 16:9; thêm ô "Xoay 180°" thay cho "Ngang ngược"). Cài đặt cũ tự được chuyển.
- Giữ màn hình luôn sáng khi mở ứng dụng (đặt sau khi camera chạy ổn định vài giây, không đặt lúc khởi tạo).
- Giảm giật khi camera đang tự lấy nét / phơi sáng / cân bằng trắng: tối ưu chuyển khung xem trước YUV→RGB: bỏ kiểm tra chỉ số từng điểm ảnh, bỏ các bước chép bộ đệm (khung đi thẳng sang texture), chuyển khung cho stream bằng bản đồ lấy mẫu tính sẵn; ImageReader xem trước thêm bộ đệm. Trước đây callback chậm giữ ImageReader làm camera giảm tốc nên vòng tự động bị trễ.
- Nhớ chế độ (ẢNH/LIVE/VIDEO/TIKTOK/STREAM) và camera trước/sau của lần dùng trước; mở lại đúng như lúc thoát.
- Đổi camera trước/sau không ngắt: khi đang livestream, bộ mã hóa và kết nối RTMP giữ nguyên, chỉ đóng/mở lại camera (hình đứng khoảng 0,5–1 giây, âm thanh vẫn chạy); không mở được camera kia thì quay lại camera cũ, vẫn giữ luồng. Khi đang quay VIDEO: lưu clip hiện tại rồi tự quay tiếp bằng camera còn lại (ra 2 tệp, vì một tệp mp4 không đổi được hướng xoay giữa chừng). Đang phát/quay thì khoá nút đổi chế độ và không mở lại camera khi chỉnh Cài đặt (áp dụng ở lần sau). TikTok đang quay vẫn không đổi được camera.

## 2511.26 — 25/11/2026
- Bitrate livestream nhập tay tự do (100–100000 kbps) trong Cài đặt → Livestream, ngoài thanh trượt và nút nhanh.
- Thêm plugin ổn định video **CSar Stab** (app riêng, cùng repo, workspace `stab-plugin/`, mã gói `zanq.fun.csarstab`): mở cổng TCP localhost theo giao thức CSAR-STB v1, nhận khung NV12 từ CSar, trả khung đã ổn định. Bộ ổn định thuần Rust: ước lượng dịch chuyển bằng khối SAD theo 3 mức độ phân giải, lọc thông cao có rò (cho phép lia máy chủ ý), dịch + phóng nhẹ bằng nội suy song tuyến; tuỳ chỉnh mức ổn định, tỉ lệ khung giữ lại, độ làm mượt.
- Bản OpenCV của plugin (feature `opencv`, backend LK optical flow + estimateAffinePartial2D + warpAffine) có job riêng trong workflow (tuỳ chọn, lỗi không ảnh hưởng bản chính). Artifact: `CSarStab-OpenCV-<phiên bản>`.
- Workflow build thêm plugin thuần Rust cùng artifact `CSar-<phiên bản>` (CSar-….apk và CSarStab-….apk). Nút "Mở app plugin CSar Stab" trong Cài đặt.

## 2411.26 — 24/11/2026
- Thêm chế độ STREAM (livestream) qua RTMP và RTMPS: tự viết giao thức RTMP (bắt tay, AMF0, chia chunk, FLV), RTMPS dùng SSLSocket của Android qua JNI (có SNI và kiểm tra tên máy chủ). Video H.264 (FLV chuẩn) hoặc H.265 (Enhanced RTMP, FourCC hvc1); âm thanh AAC từ mic chính.
- Cài đặt riêng cho stream: URL, khoá luồng, codec (H.265 chỉ bật nếu máy có bộ mã hóa), bitrate video, độ phân giải 480p/720p/1080p, FPS 24/30/60, khung chủ đạo, hướng (dọc/ngang), bitrate âm thanh. Hàng tuỳ chọn trong chế độ STREAM có nút nhanh: Ổn định, Codec, Bitrate, Độ phân giải, Hướng.
- Ổn định video qua plugin (OpenCV chạy trong app riêng): Tắt → khung hình đi thẳng tới bộ mã hóa và máy chủ; Bật → mỗi khung được gửi qua cổng localhost cho plugin xử lý rồi mới mã hóa. Cài đặt: mức ổn định, tỉ lệ khung giữ lại, độ làm mượt, cổng. Giao thức CSAR-STB v1 mô tả trong README. Plugin lỗi/không chạy thì phát tiếp không ổn định và báo cảnh báo.
- Chưa có: WHIP/WebRTC và bản plugin OpenCV (sẽ là dự án riêng).

## 2111.26.1 — 21/11/2026
- Thêm nút chọn độ phân giải ảnh cho chế độ ẢNH và LIVE (hàng tuỳ chọn): 12MP → 8MP → 4MP → 2MP (khung JPEG lớn nhất không vượt mức đã chọn, đúng tỉ lệ 4:3/16:9); cũng có trong Cài đặt → "Độ phân giải ảnh". Đổi xong camera tự mở lại.

## 2111.26 — 21/11/2026
- Sửa Live: video Live giờ cùng tỉ lệ với ảnh (4:3 → khung 4:3 như 1440x1080/1920x1440; nếu máy không có khung đúng thì chọn khung có tỉ lệ gần nhất) thay vì rơi về 16:9.
- Sửa ảnh bị nằm ngang khi cầm dọc: một số máy đã xoay sẵn điểm ảnh nên việc app tự ghi lại EXIF Orientation theo góc cảm biến làm xoay thêm lần nữa. Giờ ưu tiên EXIF hướng có sẵn từ camera; nếu không có mà ảnh đã là khổ dọc thì coi như đã xoay; chỉ khi còn lại mới suy từ góc cảm biến. Áp dụng cho ảnh thường, HDR, Live và các định dạng PNG/WebP/HEIC.

## 1911.26.1 — 19/11/2026
- Live: sửa thời lượng trước/sau khi chụp. Bộ mã hóa Live đặt khung chủ đạo mỗi 0,25 giây (trước là 1 giây) và clip bắt đầu tại khung chủ đạo gần nhất mốc (chụp − 1,5 s) thay vì khung trước mốc, nên trước đây phần "trước khi chụp" có thể dài tới ~2,5 giây; giờ ≈ 1,5 giây trước + 1,5 giây sau. XMP Motion Photo ghi đúng thời điểm ảnh tĩnh trong clip (MotionPhotoPresentationTimestampUs) thay vì 0.
- Ghi thông số chụp (EXIF) vào ảnh JPEG và PNG: hãng + mẫu máy, tiêu cự ống kính (mm) và quy đổi 35 mm, ISO, khẩu độ f, EV, tốc độ màn trập, flash, ngày giờ, hướng ảnh, phần mềm "CSar". Số liệu lấy từ kết quả chụp thật của camera. HDR: lấy khung EV gần 0. Tắt/bật ở Cài đặt → "Ghi thông số chụp vào ảnh". Chưa ghi EXIF cho WebP/HEIC.

## 1911.26 — 19/11/2026
- Đổi mã gói từ `zanq.fun.camera` sang `zanq.fun.csar` để cài song song với app Java gốc (hai app riêng, không ghi đè nhau). Thư mục dữ liệu mới: `Android/data/zanq.fun.csar/files/`; cài đặt của bản trước không tự chuyển sang. Ảnh/video vẫn lưu ở DCIM/Csan.

## 1811.26.5 — 18/11/2026
- Đổi tên ứng dụng thành CSar: nhãn dưới icon, tiêu đề trong app, tên tệp APK (CSar-<phiên bản>.apk) và tên artifact trên GitHub. Mã gói `zanq.fun.camera` và thư mục DCIM/Csan giữ nguyên để không mất dữ liệu cũ.

## 1811.26.4 — 18/11/2026
- Giao diện đồng đều ở mọi chế độ (Ảnh/Live/Video/TikTok): thanh trên luôn một hàng (tên + Lưới + Cài đặt); thanh dưới có chiều cao cố định, bốn hàng luôn ở cùng vị trí: tuỳ chọn → zoom → chế độ → nút chụp.
- Hàng tuỳ chọn đổi theo chế độ, mỗi nút bấm để chuyển giá trị: Ảnh (Flash, HDR, Hẹn giờ, Tỉ lệ); Live (Flash, Hẹn giờ, Tỉ lệ); Video (Chống rung, Độ phân giải, Tỉ lệ); TikTok (Nhạc, Tốc độ, Thời lượng, Tỉ lệ).
- Thông báo và thời gian quay vẽ đè lên đầu ảnh xem trước (tự ẩn sau 6–12 giây), không còn chiếm chỗ trong bố cục.
- Tỉ lệ 16:9: hàng tuỳ chọn ẩn, bấm "⋯ Tùy chọn" để mở.

## 1811.26.3 — 18/11/2026
- Sửa vùng đen "chạy lên trên" khi đổi chế độ: thanh điều khiển trước đây chỉ có chiều cao tối thiểu nên giữ chiều cao cũ từ khung trước khi ảnh xem trước tạm mất. Giờ chiều cao tính cố định mỗi khung hình (max của phần dư dưới ảnh và ước lượng nội dung, cộng thêm 3 hàng TikTok khi hiện); phần dư dưới ảnh được nhớ lại khi ảnh tạm mất.

## 1811.26.2 — 18/11/2026
- Sửa giao diện nhấp nháy lên xuống: bỏ cách đo chiều cao thanh điều khiển ở khung trước để tính khoảng đệm cho khung sau (hai giá trị đuổi nhau). Thanh điều khiển giờ cao tối thiểu bằng phần dư dưới ảnh xem trước và xếp sát mép dưới (bố cục từ dưới lên), không còn vòng phản hồi.

## 1811.26.1 — 18/11/2026
- Sửa TikTok "Không mở được ...mp4": mở tệp bằng file descriptor (setDataSourceFd) thay vì đường dẫn; cũng áp dụng cho tệp nhạc.
- Xem trước nét hơn: chuyển YUV→RGB ở độ phân giải đầy đủ (trước đây giảm một nửa rồi phóng to), chọn khung xem trước lớn hơn (~1,4 triệu điểm ảnh).
- Video hỗ trợ tỉ lệ 4:3 (chọn trong Cài đặt → Tỉ lệ; 4:3 dùng khung như 1440x1080), nếu máy không có thì dùng 16:9.
- Tỉ lệ 16:9: thanh điều khiển nền rất mờ, chỉ hiện zoom, chế độ, chụp; thông báo tự ẩn sau 4 giây; TikTok có nút "⋯ Tùy chọn" để mở/ẩn hàng nhạc, tốc độ, thời lượng.
- Nút zoom/chế độ/đèn pin có nền tối bo tròn để dễ đọc trên ảnh.

## 1811.26 — 18/11/2026
- Sửa thời lượng video sai (9 giây hiện 49:39:09): mốc thời gian camera là mốc tuyệt đối theo giờ máy; giờ chuẩn hoá về 0 cho cả hình và tiếng (quay video, TikTok).
- Xem trước phủ kín: ảnh xem trước nằm ngay dưới thanh trên, rộng hết màn hình; phần dư phía dưới do thanh điều khiển lấp (không còn dải đen). Tỉ lệ 16:9 thì thanh điều khiển trong suốt đè lên phần dưới của ảnh.
- Live có âm thanh: mic ghi liên tục vào bộ đệm vòng cùng với hình, clip Live ghép cả tiếng (cần quyền micro và bật "Ghi âm thanh").
- TikTok: ghi lỗi chi tiết (hiện ở dòng trạng thái, lưu thêm csan_log.txt trong thư mục app) và mở tệp đầu ra ở chế độ đọc-ghi; chuẩn hoá mốc thời gian khi đổi tốc độ.

## 1711.26.3 — 17/11/2026
- Thêm icon ứng dụng (máy ảnh, đủ các độ phân giải mipmap).
- Ảnh và video lưu vào thư viện máy ở DCIM/Csan (qua MediaStore, không cần thêm quyền); xong thì xoá bản tạm trong thư mục app. Nếu không ghi được thì giữ tệp trong thư mục app và báo lý do.
- Zoom mượt: chụm 2 ngón hoặc bấm nút 1x/2x/3x/5x chỉ đổi mục tiêu, hệ số zoom trượt dần theo từng khung hình.
- Bỏ CameraX khỏi kế hoạch; Camera API 1 để sau.

## 1711.26.2 — 17/11/2026
- Sửa font: đính kèm DejaVu Sans (đủ dấu tiếng Việt), hết ô vuông.
- Sửa xem trước bị xoay ngang: bỏ đọc mã khoá SENSOR_ORIENTATION (đọc sai → 0); dùng 90° (sau) / 270° (trước), thêm mục "Xoay xem trước/ảnh thêm" trong Cài đặt để chỉnh nếu máy khác.
- TikTok: tốc độ và thời lượng chuyển thành nút chọn luôn hiện ở phía dưới; danh sách nhạc báo rõ lỗi JNI/quyền và tự quét thư mục Music/Download… nếu MediaStore trống.
- Nút thanh trên to hơn ~20%.

## 1711.26.1 — 17/11/2026
- Sửa bước đặt tên APK trong workflow (cp lỗi khi có nhiều tệp khớp `*.apk`): chọn đúng `CSan.apk`, in danh sách thư mục để chẩn đoán. Build + ký APK đã thành công.
- Bỏ cảnh báo `pos_ms` không dùng.

## 1711.26 — 17/11/2026
- Sửa lỗi biên dịch: eframe 0.29.1 không có `NativeOptions::android_app`; chuyển sang `event_loop_builder` + `with_android_app` của winit (thêm phụ thuộc `winit` 0.30 với `android-native-activity`).
- Ghi rõ kiểu f32 cho các `Stroke::new` để hết cảnh báo của trình biên dịch mới.

## 1511.26.3 — 15/11/2026
- Sửa lỗi build: cargo-apk 0.10 không cho đặt version_name/version_code trong Cargo.toml. Bỏ hai dòng đó; `version` Cargo đổi sang YY.MM.DD (26.11.15-3) để cargo-apk tự suy versionCode tăng đúng theo ngày; số hiển thị 1511.26.3 nằm ở `display_version` (dùng cho tiêu đề app và tên APK).

## 1511.26.2 — 15/11/2026
- Sửa lỗi build "Invalid semver": cargo-apk chỉ nhận phiên bản Cargo có mỗi số <= 255, nên `version` trong Cargo.toml đổi sang dạng DD.MM.YY (15.11.26-2); phiên bản hiển thị 1511.26.2 nằm ở `version_name`. App và tên APK vẫn dùng 1511.26.2.

## 1511.26.1 — 15/11/2026
- Sửa workflow: ghim build-tools 34.0.0 + NDK mặc định của runner, bỏ biến ANDROID_SDK_ROOT cũ, in thông tin SDK/NDK để chẩn đoán lỗi "Invalid semver" của cargo-apk.

## 1511.26 — 15/11/2026
- Live (ảnh động): bộ mã hóa chạy nền giữ ~6 giây gần nhất, cắt clip ±1,5 giây quanh lúc bấm chụp, ghép thành Motion Photo (JPEG + XMP Google/OPlus + MP4).
- TikTok: chọn nhạc trên máy, cắt đoạn nhạc, nghe thử, thời lượng 15/30/60 giây, tốc độ 3x/2x/1x/0,5x/0,25x; ghép nhạc (giải mã → AAC) và đổi tốc độ bằng co/giãn mốc thời gian (như TikMux).
- HEIC: mã hóa HEVC bằng phần cứng rồi tự đóng gói HEIF; chỉ dùng khi nhỏ hơn JPEG rõ rệt, nếu không tự lưu JPEG.
- Thước thăng bằng (gia tốc kế): đường ngang khi cầm dọc, bong bóng khi đặt phẳng.
- Micro: luôn dùng mic chính của máy (đã bỏ định tuyến mic Bluetooth).
- Camera API 1 / CameraX: không port (cần thư viện Java/AndroidX). Thay bằng "chế độ tương thích": nếu mở camera lỗi, tự thử lại với kích thước nhỏ hơn.
- Chưa có: Live định dạng HEIC (HeifXmp), màn hình MoreSettings.

## 1411.26.1 — 14/11/2026
- Quay video (H.264/HEVC) kèm âm thanh AAC, 720p/1080p/4K, bitrate, chống rung EIS/OIS, cho giảm fps khi thiếu sáng.
- Ổn định video qua server (StabClient) sau khi quay.
- HDR ghép 3 ảnh (HdrFuse port sang Rust): thủ công/tự động theo cảnh.
- Chụp đêm (tăng EV + khử nhiễu chất lượng cao), flash tự động/bật, đèn pin, hẹn giờ 3/10 giây.
- Zoom (chụm 2 ngón + nút), chạm lấy nét/đo sáng, lưới 3x3, tỉ lệ 4:3 / 16:9.
- Lưu ảnh JPEG / PNG / WebP, chất lượng JPEG chỉnh được.
- Màn hình Cài đặt đầy đủ hơn. versionCode đổi sang dạng YYMMDDNN.
- Chưa có: Live (ảnh động), TikTok (nhạc/cắt), HEIC, thước thăng bằng, Camera API 1/CameraX, mic bluetooth.

## 1411.26 — 14/11/2026
- Khởi tạo dự án Rust (egui + NDK Camera2), build APK bằng GitHub Actions.
- Xem trước camera, chụp JPEG, đổi camera trước/sau.
- Gửi ảnh lên server khử nhiễu, cài đặt lưu tệp.
- Chưa có: quay video, HDR, HEIC, zoom/flash, EIS/OIS, giao diện iOS, MoreSettings.
