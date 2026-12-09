# BubuDudu

Pet floating cho 2 người. Một người gửi tin -> con pet của người gửi chạy ra một góc ngẫu nhiên trên màn hình người nhận.
Người nhận bấm vào pet để xem, bấm "Ẩn" -> pet chạy vô, người gửi thấy "đã xem".

## Server (máy ở nhà)

```bash
cd server && npm install && npm start
```

Mặc định port `8787` (đổi bằng `PORT=9000 npm start`). Tin gửi lúc người kia offline được giữ trong RAM, khởi động lại server là mất.

Truy cập từ ngoài nhà: dễ nhất là cài Tailscale trên máy server và 2 máy client, rồi dùng `ws://<ip-tailscale>:8787`.
Hoặc mở port 8787 trên router (port forwarding) và dùng `ws://<ip-public>:8787`.

## Client

Chạy dev: `cd client && npm install && npm start`

Build file cài:

- macOS: `npm run dist:mac` -> `dist/BubuDudu-1.0.0-universal.dmg`
- Windows: `npm run dist:win` -> `dist/BubuDudu Setup 1.0.0.exe`

App chưa ký (không lên store), nên lần đầu mở:

- macOS: kéo vào Applications, rồi chạy `xattr -cr /Applications/BubuDudu.app` (hoặc chuột phải > Open).
- Windows: SmartScreen báo -> "More info" > "Run anyway".

App nằm trên thanh menu (macOS) / khay hệ thống (Windows). Bấm icon để mở cửa sổ gửi tin và Cài đặt:
server, mã phòng (2 người nhập giống nhau), tên, nhân vật của mình (Bubu hoặc Dudu).

## Hình Bubu và Dudu

Bubu = gấu trúc trắng, Dudu = gấu nâu (theo cách fan gọi). Sticker động nền trong suốt (.webp) lấy từ Tenor, nằm trong `client/assets/pets/`:

```
bubu/idle, bubu/walk       gấu trúc một mình (đứng / đi)
dudu/idle, dudu/walk       gấu nâu một mình
couple/idle, couple/walk   cả hai con, dùng chung cho cả Bubu và Dudu
```

Mỗi lần pet chạy ra, app chọn ngẫu nhiên 1 sticker "đi" của nhân vật người gửi, và 1 sticker "đứng" từ nhân vật đó + couple.
Thiếu sticker "đi" thì dùng sticker đứng và nhún nhún. Thêm file gif/webp/png/apng/svg vào các thư mục trên trước khi build,
hoặc vào thư mục pets trong máy (đường dẫn hiện ở cuối phần Cài đặt) với cùng cấu trúc.

## Version và tự cập nhật

Version nằm trong `client/package.json`, hiện trong cửa sổ app và menu khay. Server phát file cập nhật ở `http://<server>:8787/updates/`.
App kiểm tra lúc kết nối và mỗi 6 tiếng; có bản mới thì hiện "Có bản mới vX" + nút Cập nhật (cũng có trong menu khay).
Bấm là app tự tải, kiểm tra sha512, cài và mở lại.

Phát hành bản mới (trên máy build):

```bash
cd client
npm version patch --no-git-tag-version
npm run release
```

`npm run release` build macOS + Windows rồi chép file vào `server/updates/` kèm `latest.json`.
Nếu server ở máy khác: `node scripts/release.js /đường/dẫn/tới/server/updates` sau khi build, hoặc chép thư mục `server/updates` sang.

## Test 2 người trên 1 máy

```bash
cd server && npm start
cd client && BUBU_PROFILE=a npm start
cd client && BUBU_PROFILE=b npm start
```

Mỗi profile có settings riêng; cài cùng server `ws://localhost:8787` và cùng mã phòng.
