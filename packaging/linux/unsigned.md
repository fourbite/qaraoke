## Linux

For a computer with an Intel or AMD processor and Ubuntu 24.04, Fedora 40 or anything later. The file is the whole app,
and there is nothing to install:

1. Put `Qaraoke-…-linux-x64.AppImage` where it can stay, such as a folder for apps in your home folder.
2. Allow it to run. In the file manager that is in its properties, as "Executable as Program" or "Allow executing file as
   program". In a terminal: `chmod +x Qaraoke-*.AppImage`
3. Open it.

If it says that it cannot mount an AppImage, the package `fuse3` is missing. To remove Qaraoke, delete the file. Your songs
and settings stay.

สำหรับเครื่องที่ใช้ชิป Intel หรือ AMD และ Ubuntu 24.04, Fedora 40 หรือใหม่กว่า ไฟล์นี้คือแอปทั้งตัว ไม่ต้องติดตั้งอะไร

1. วาง `Qaraoke-…-linux-x64.AppImage` ไว้ในที่ที่จะเก็บถาวร เช่น โฟลเดอร์สำหรับแอปในโฮมของคุณ
2. อนุญาตให้ไฟล์ทำงาน ในตัวจัดการไฟล์อยู่ที่ Properties ชื่อ "Executable as Program" หรือ "Allow executing file as program"
   หรือพิมพ์ในเทอร์มินัล `chmod +x Qaraoke-*.AppImage`
3. เปิดไฟล์

ถ้าขึ้นว่า mount AppImage ไม่ได้ แปลว่ายังไม่มีแพ็กเกจ `fuse3` ถ้าจะเอาแอปออก ลบไฟล์นี้ได้เลย เพลงและการตั้งค่าของคุณยังอยู่
