# ปัญหาที่รู้แล้ว / Known problems

ดูที่นี่ก่อนแจ้งปัญหา ถ้ามีอยู่แล้วก็ไม่ต้องแจ้งซ้ำ ถ้าไม่มี [แจ้งได้ที่นี่](https://github.com/fourbite/qaraoke/issues/new/choose)
หรือเขียนถึง qaraoke@fourbite.dev ไม่แน่ใจว่าเป็นปัญหาไหม ถามใน [Discord](https://discord.gg/EfhAApyK5p) ก่อนได้

Look here before you report a problem. Not sure that it is one? Ask on [Discord](https://discord.gg/EfhAApyK5p). [English is below](#known-problems-in-01).

## ปัญหาที่รู้แล้วในรุ่น 0.1

| ปัญหา | ทำอย่างไรได้ตอนนี้ | แก้ในรุ่น |
|---|---|---|
| เพลงที่เพิ่งใส่ในโฟลเดอร์ยังไม่ขึ้น | ปิดแล้วเปิดแอปใหม่ | [0.2](https://github.com/fourbite/qaraoke/issues/68) |
| แอปไม่อัปเดตเอง | ดูรุ่นใหม่ที่หน้า [Releases](https://github.com/fourbite/qaraoke/releases) | [0.2](https://github.com/fourbite/qaraoke/issues/18) |
| ทีวีกับโน้ตบุ๊กแสดงคนละหน้าจอไม่ได้ | ให้ทีวีแสดงภาพเดียวกับเครื่อง แล้วค้นเพลงระหว่างเพลงเล่น | [0.2](https://github.com/fourbite/qaraoke/issues/20) |
| กด Tab ค้างแล้วเสียงนำเปิดปิดสลับไปมา | กด Tab สั้น ๆ ครั้งเดียว | [0.2](https://github.com/fourbite/qaraoke/issues/61) |
| เมนูและปุ่มมีแต่ภาษาไทย | ยังไม่มีวิธี | [0.2](https://github.com/fourbite/qaraoke/issues/65) |
| เพลง NCN บางเพลงถูกข้าม และบอกว่าเนื้อเพลงหรือจังหวะไม่ครบ ทั้งที่ครบ | ยังไม่มีวิธี | [0.2](https://github.com/fourbite/qaraoke/issues/163) |
| ใช้ได้เฉพาะ Mac ที่ใช้ชิป Apple | ยังไม่มีวิธี | Windows [0.2](https://github.com/fourbite/qaraoke/issues/17) Linux [1.0](https://github.com/fourbite/qaraoke/issues/83) |

### ไม่ใช่บั๊ก แต่เจอบ่อย

| ที่เห็น | ทำอย่างไร |
|---|---|
| ไม่รู้ว่าใช้รุ่นไหนอยู่ | ตั้งแต่รุ่น 0.2 กด Cmd + , แล้วลงไปที่ `เกี่ยวกับ Qaraoke` ใกล้ท้ายสุด กด Enter เพื่อคัดลอกรุ่นและระบบ ในรุ่น 0.1 ดูจากชื่อไฟล์ที่ดาวน์โหลด เช่น `Qaraoke-0.1.0` |
| เนื้อเพลงมาก่อนเสียง เมื่อใช้ลำโพงไร้สาย | กด Cmd + , เลือก `จังหวะเนื้อเพลง` แล้วกด Enter จากนั้นกดซ้ายหรือขวาจนไฟกะพริบพร้อมเสียงกลอง แอปจำค่าแยกตามลำโพง |
| เสียงจากหูฟังหรือลำโพง Bluetooth ขาดหายไปได้นานถึงครึ่งวินาที โดยเฉพาะตอนที่เครื่องทำงานหนัก | ต่อลำโพงด้วยสาย หรือใช้ลำโพงในเครื่อง สองแบบนี้เสียงขาดได้เหมือนกันถ้าเครื่องทำงานหนักมาก แต่นาน ๆ ครั้ง |
| ตัวอักษรในเนื้อเพลงเพี้ยน | เปิดเพลงนั้น กด Cmd + I แล้วเลือกแบบอื่นใต้ `ตัวอักษร` |
| ปิดเสียงนำแล้วทำนองยังดัง หรือเครื่องดนตรีอื่นหายไป | เปิดเพลงนั้น กด Cmd + I แล้วเลือกช่องอื่นใต้ `เสียงนำ` |
| บางไฟล์ไม่ขึ้นในรายการเพลง | กด Cmd + E เพื่อดูไฟล์ที่ข้ามพร้อมเหตุผล แอปอ่าน `.kar` และเพลง NCN (`.mid` + `.lyr` + `.cur`) อ่าน EMK, MP3 และวิดีโอไม่ได้ |

## Known problems in 0.1

| Problem | What you can do now | Fixed in |
|---|---|---|
| A song that you just put in the folder is not there | Close the app and open it again | [0.2](https://github.com/fourbite/qaraoke/issues/68) |
| The app does not update itself | Look for a new version on [Releases](https://github.com/fourbite/qaraoke/releases) | [0.2](https://github.com/fourbite/qaraoke/issues/18) |
| The television and the laptop cannot show different screens | Mirror the screen to the television, and look for songs while one plays | [0.2](https://github.com/fourbite/qaraoke/issues/20) |
| Tab held down turns the guide melody on and off again and again | Press Tab once, and let go | [0.2](https://github.com/fourbite/qaraoke/issues/61) |
| The app is in Thai only | Nothing yet | [0.2](https://github.com/fourbite/qaraoke/issues/65) |
| Some NCN songs are skipped because a part of the lyrics or the timing is missing, although nothing is | Nothing yet | [0.2](https://github.com/fourbite/qaraoke/issues/163) |
| It runs only on a Mac with Apple silicon | Nothing yet | Windows [0.2](https://github.com/fourbite/qaraoke/issues/17), Linux [1.0](https://github.com/fourbite/qaraoke/issues/83) |

### Not a bug, but it comes up often

| What you see | What to do |
|---|---|
| You do not know which version you have | From 0.2 on, press Cmd + , and go down to `About Qaraoke`, near the end. Enter copies the version and the system. In 0.1, look at the name of the file you downloaded, such as `Qaraoke-0.1.0` |
| With a wireless speaker, the words come before the sound | Press Cmd + , and choose `จังหวะเนื้อเพลง` (lyric timing), then Enter. Press left or right until the light goes on with the drum. The app keeps this for each speaker |
| The sound of Bluetooth headphones or speakers stops for up to half a second, above all on a busy computer | Use a cable or the built-in speaker. On a very busy computer their sound can stop for a moment too, but rarely |
| The lyrics are garbled | Open the song, press Cmd + I and choose another one under `ตัวอักษร` (text) |
| The melody plays on with the guide melody off, or another instrument is gone | Open the song, press Cmd + I and choose another channel under `เสียงนำ` (guide melody) |
| Some files are not in the list | Press Cmd + E to see the skipped files and why. The app reads `.kar` and NCN songs (`.mid` + `.lyr` + `.cur`). It does not read EMK, MP3 or video |

Screen readers are not tested yet: see [Accessibility](../ACCESSIBILITY.md). All open bugs are in the
[Bugs view](https://github.com/orgs/fourbite/projects/2/views/6) of the board.
