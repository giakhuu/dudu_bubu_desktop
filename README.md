# BubuDudu

Pet floating cho 2 người. Một người gửi tin -> con pet của người gửi chạy ra một góc ngẫu nhiên trên màn hình người nhận.
Người nhận bấm vào pet để xem, bấm "Ẩn" -> pet chạy vô, người gửi thấy "đã xem".

App viết bằng Tauri (Rust + HTML/CSS), chạy trên macOS và Windows. Server viết bằng Node.

## Cài app

Tải file cài ở [Releases](https://github.com/giakhuu/dudu_bubu_desktop/releases/latest):

- macOS: file `.dmg`, kéo vào Applications, rồi chạy `xattr -cr /Applications/BubuDudu.app` (app chưa ký).
- Windows: file `-setup.exe`. SmartScreen báo -> "More info" > "Run anyway".

App nằm trên thanh menu (macOS) / khay hệ thống (Windows). Bấm icon để mở cửa sổ gửi tin và Cài đặt:
server, mã phòng (2 người nhập giống nhau), tên, nhân vật của mình (Bubu hoặc Dudu).

## Server (máy ở nhà)

```bash
cd server && npm install && npm start
```

Mặc định port `8787` (đổi bằng `PORT=9000 npm start`). Tin gửi lúc người kia offline được giữ trong RAM, khởi động lại server là mất.

Truy cập từ ngoài nhà: dễ nhất là cài Tailscale trên máy server và 2 máy client, rồi dùng `ws://<ip-tailscale>:8787`.
Hoặc mở port 8787 trên router (port forwarding) và dùng `ws://<ip-public>:8787`.

## Hình Bubu và Dudu

Bubu = gấu trúc trắng, Dudu = gấu nâu (theo cách fan gọi). Sticker động nền trong suốt (.webp) lấy từ Tenor, nằm trong `client/assets/pets/`:

```
bubu/idle, bubu/walk       gấu trúc một mình (đứng / đi)
dudu/idle, dudu/walk       gấu nâu một mình
couple/idle, couple/walk   cả hai con, dùng chung cho cả Bubu và Dudu
```

Mỗi lần pet chạy ra, app chọn ngẫu nhiên 1 sticker "đi" của nhân vật người gửi, và 1 sticker "đứng" từ nhân vật đó + couple.
Thiếu sticker "đi" thì dùng sticker đứng và nhún nhún. Thêm gif/webp/png/apng/svg vào các thư mục trên trước khi build,
hoặc vào thư mục pets trong máy (đường dẫn hiện ở cuối phần Cài đặt) với cùng cấu trúc.

## Phát triển

Cần Node 22+ và Rust.

```bash
cd client && npm install
npm run dev
```

Test 2 người trên 1 máy: chạy server, rồi mở 2 bản với profile khác nhau (mỗi profile có settings riêng):

```bash
cd client/src-tauri && cargo build
BUBU_PROFILE=a ./target/debug/bubududu
BUBU_PROFILE=b ./target/debug/bubududu
```

## Version và tự cập nhật

Version nằm trong `client/package.json`, hiện trong cửa sổ app và menu khay.
App kiểm tra `latest.json` của GitHub Release mới nhất lúc mở và mỗi 6 tiếng; có bản mới thì hiện nút Cập nhật
(cũng có trong menu khay). Bấm là app tự tải, kiểm tra chữ ký, cài và mở lại.

Phát hành bản mới:

```bash
cd client && npm version patch --no-git-tag-version
git commit -am "Bump version to x.y.z"
git tag vx.y.z && git push origin main vx.y.z
```

GitHub Actions build macOS + Windows và tạo Release kèm `latest.json`.

Bản cập nhật được ký bằng khoá riêng ở `~/.tauri/bubududu.key` (không nằm trong repo; mất khoá là các bản đã cài không cập nhật được nữa).
Workflow cần secret `TAURI_SIGNING_PRIVATE_KEY` chứa nội dung file khoá đó.
