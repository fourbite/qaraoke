# ปัญหาที่รู้แล้ว / Known problems

ดูที่นี่ก่อนแจ้งปัญหา ถ้ามีอยู่แล้วก็ไม่ต้องแจ้งซ้ำ ถ้าไม่มี [แจ้งได้ที่นี่](https://github.com/fourbite/qaraoke/issues/new/choose)
หรือเขียนถึง qaraoke@fourbite.dev ไม่แน่ใจว่าเป็นปัญหาไหม ถามใน [Discord](https://discord.gg/EfhAApyK5p) ก่อนได้

Look here before you report a problem. Not sure that it is one? Ask on [Discord](https://discord.gg/EfhAApyK5p). [English is below](#known-problems-in-02).

## ปัญหาที่รู้แล้วในรุ่น 0.2

**ใช้รุ่น 0.1 อยู่:** รุ่นนั้นอัปเดตเองไม่ได้ ให้[ดาวน์โหลด 0.2](https://github.com/fourbite/qaraoke/releases/latest) มาวางทับเองหนึ่งครั้ง ตั้งแต่ 0.2 แอปจะอัปเดตเอง

บน Windows กด Ctrl ตรงที่หน้านี้เขียนว่า Cmd

| ปัญหา | ทำอย่างไรได้ตอนนี้ | แก้ในรุ่น |
|---|---|---|
| Windows เตือนก่อนเปิดตัวติดตั้ง | [ทำตามนี้](#windows-เตือนก่อนเปิดตัวติดตั้ง) | ยังไม่กำหนด |
| เพลงที่ชื่อขึ้นต้นด้วย เ แ โ ใ ไ ไปอยู่ท้ายรายการ | พิมพ์ชื่อเพลงเพื่อหา การค้นหาไม่มีปัญหานี้ | [0.4](https://github.com/fourbite/qaraoke/issues/218) |
| บางเพลงเครื่องดนตรีหายไป หรือเล่นผิดความเร็ว หรือถูกข้ามเพราะไม่มีดนตรีในไฟล์ ทั้งที่มี | ถ้าผิดแค่ความเร็ว กด Shift + ซ้าย หรือขวา แอปจำไว้ให้ ถ้าเครื่องดนตรีหายหรือเพลงถูกข้าม ยังไม่มีวิธี | [0.4](https://github.com/fourbite/qaraoke/issues/235) |
| เพลง NCN บางเพลงมีแต่ดนตรี เนื้อเพลงไม่ขึ้น พบน้อยมาก | กด Cmd + ขวา เพื่อไปเพลงถัดไป เนื้อเพลงในไฟล์ตั้งเวลาไว้หลังดนตรีจบ ตั้งแต่ 0.4 แอปจะข้ามไฟล์แบบนี้และบอกเหตุผล | [0.4](https://github.com/fourbite/qaraoke/issues/176) |
| เปิดแอปตอนที่ยังคัดลอกเพลงไม่เสร็จ แอปบอกว่าข้ามไฟล์ | รอสักครู่หลังคัดลอกเสร็จ เพลงจะขึ้นเอง ไม่ต้องสนใจข้อความนั้น | [1.0](https://github.com/fourbite/qaraoke/issues/167) |
| ใช้ได้เฉพาะ Mac ที่ใช้ชิป Apple และ Windows 11 | ยังไม่มีวิธี | Linux [1.0](https://github.com/fourbite/qaraoke/issues/83) |

### Windows เตือนก่อนเปิดตัวติดตั้ง

ตัวติดตั้งสำหรับ Windows ยังไม่มีลายเซ็นดิจิทัล Windows 11 จึงเตือนก่อนเปิด ปุ่มเป็นภาษาอังกฤษหรือไทยตามภาษาของเครื่อง

1. ถ้า Microsoft Edge บอกว่าไฟล์นี้ไม่ค่อยมีคนดาวน์โหลด (`isn't commonly downloaded`) กดจุดสามจุดข้างไฟล์ เลือก `Keep` แล้วกด `Show more` และ `Keep anyway` เบราว์เซอร์อื่นก็ให้เลือกเก็บไฟล์ไว้
2. เปิดไฟล์ เมื่อขึ้นว่า `Windows protected your PC` กด `More info` (ข้อมูลเพิ่มเติม)
3. กด `Run anyway` (เรียกใช้ต่อไป)

ทำแบบนี้กับไฟล์จาก[หน้า Releases ของเรา](https://github.com/fourbite/qaraoke/releases/latest)เท่านั้น
ถ้าไม่มีปุ่ม `Run anyway` เครื่องอาจเปิด Smart App Control ไว้ หรือเป็นเครื่องของบริษัท ซึ่งไม่เปิดแอปที่ไม่มีลายเซ็น
อย่าปิด Smart App Control เพื่อแอปนี้ ใช้เครื่องอื่นแทน

### ไม่ใช่บั๊ก แต่เจอบ่อย

| ที่เห็น | ทำอย่างไร |
|---|---|
| ไม่รู้ว่าใช้รุ่นไหนอยู่ | กด Cmd + , แล้วลงไปที่ `เกี่ยวกับ Qaraoke` ใกล้ท้ายสุด กด Enter เพื่อคัดลอกรุ่นและระบบ ถ้าไม่มีแถวนี้ คุณใช้รุ่น 0.1 อยู่ |
| แอปเป็นภาษาที่อ่านไม่ออก | กด Cmd + , เลื่อนไปที่ `ภาษา / Language` แล้วกดซ้ายหรือขวา |
| เนื้อเพลงมาก่อนเสียง เมื่อใช้ลำโพงไร้สาย | กด Cmd + , เลือก `จังหวะเนื้อเพลง` แล้วกด Enter จากนั้นกดซ้ายหรือขวาจนไฟกะพริบพร้อมเสียงกลอง แอปจำค่าแยกตามลำโพง |
| เสียงจากหูฟังหรือลำโพง Bluetooth ขาดหายไปได้นานถึงครึ่งวินาที โดยเฉพาะตอนที่เครื่องทำงานหนัก | ต่อลำโพงด้วยสาย หรือใช้ลำโพงในเครื่อง สองแบบนี้เสียงขาดได้เหมือนกันถ้าเครื่องทำงานหนักมาก แต่นาน ๆ ครั้ง |
| ตัวอักษรในเนื้อเพลงเพี้ยน | เปิดเพลงนั้น กด Cmd + I แล้วเลือกแบบอื่นใต้ `ตัวอักษร` |
| ปิดเสียงนำแล้วทำนองยังดัง หรือเครื่องดนตรีอื่นหายไป | เปิดเพลงนั้น กด Cmd + I แล้วเลือกช่องอื่นใต้ `เสียงนำ` |
| บางไฟล์ไม่ขึ้นในรายการเพลง | กด Cmd + E เพื่อดูไฟล์ที่ข้ามพร้อมเหตุผล แอปอ่าน `.kar` และเพลง NCN (`.mid` + `.lyr` + `.cur`) อ่าน EMK, MP3 และวิดีโอไม่ได้ |

## Known problems in 0.2

**You have 0.1?** It does not update itself. [Download 0.2](https://github.com/fourbite/qaraoke/releases/latest) once by hand and put it over the old one. From 0.2 on, updates come by themselves.

On Windows, press Ctrl where this page says Cmd.

| Problem | What you can do now | Fixed in |
|---|---|---|
| Windows warns before it opens the setup | [Go on like this](#windows-warns-before-it-opens-the-setup) | Not planned yet |
| Songs that begin with เ, แ, โ, ใ or ไ stand at the end of the list | Type the title. The search finds them as always | [0.4](https://github.com/fourbite/qaraoke/issues/218) |
| In some songs, instruments are missing or the speed is wrong, or the song is skipped because there is no music in the file, although there is | When only the speed is wrong, press Shift + Left or Right, and the app remembers it. For missing instruments and a skipped song, nothing yet | [0.4](https://github.com/fourbite/qaraoke/issues/235) |
| A few NCN songs play, but their words never come. This is very rare | Press Cmd + Right for the next song. The file has its words after the end of the music. From 0.4 on, such a file is skipped, with the reason | [0.4](https://github.com/fourbite/qaraoke/issues/176) |
| When the app starts while songs are still being copied, it says that a file was skipped | Wait a moment after the copy is done. The song comes by itself, and you can ignore the message | [1.0](https://github.com/fourbite/qaraoke/issues/167) |
| It runs only on a Mac with Apple silicon and on Windows 11 | Nothing yet | Linux [1.0](https://github.com/fourbite/qaraoke/issues/83) |

### Windows warns before it opens the setup

The setup for Windows has no digital signature yet, so Windows 11 warns before it opens it:

1. When Microsoft Edge says that the file `isn't commonly downloaded`, click the three dots next to it and choose `Keep`, then `Show more` and `Keep anyway`. In another browser, choose to keep the file too.
2. Open the file. When you see `Windows protected your PC`, click `More info`.
3. Click `Run anyway`.

Only do this with a file from [our Releases page](https://github.com/fourbite/qaraoke/releases/latest). If there is no
`Run anyway`, the computer may have Smart App Control on or belong to a company, and does not open apps without a
signature. Do not turn Smart App Control off for this app. Use another computer.

### Not a bug, but it comes up often

| What you see | What to do |
|---|---|
| You do not know which version you have | Press Cmd + , and go down to `About Qaraoke`, near the end. Enter copies the version and the system. If that row is not there, you have 0.1 |
| The app is in a language that you cannot read | Press Cmd + , and go down to `ภาษา / Language`, then press Left or Right |
| With a wireless speaker, the words come before the sound | Press Cmd + , and choose `Lyric timing`, then Enter. Press Left or Right until the light blinks with the drum. The app keeps this for each speaker |
| The sound of Bluetooth headphones or speakers stops for up to half a second, above all on a busy computer | Use a cable or the built-in speaker. On a very busy computer their sound can stop for a moment too, but rarely |
| The lyrics are garbled | Open the song, press Cmd + I and choose another one under `Text` |
| The melody plays on with the guide melody off, or another instrument is gone | Open the song, press Cmd + I and choose another channel under `Guide melody` |
| Some files are not in the list | Press Cmd + E to see the skipped files and why. The app reads `.kar` and NCN songs (`.mid` + `.lyr` + `.cur`). It does not read EMK, MP3 or video |

Screen readers are not tested yet: see [Accessibility](../ACCESSIBILITY.md). All open bugs are in the
[Bugs view](https://github.com/orgs/fourbite/projects/2/views/6) of the board.
