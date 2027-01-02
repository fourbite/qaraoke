# ปัญหาที่รู้แล้ว / Known problems

ดูที่นี่ก่อนแจ้งปัญหา ถ้ามีอยู่แล้วก็ไม่ต้องแจ้งซ้ำ ถ้าไม่มี [แจ้งได้ที่นี่](https://github.com/fourbite/qaraoke/issues/new/choose)
หรือเขียนถึง qaraoke@fourbite.dev ไม่แน่ใจว่าเป็นปัญหาไหม ถามใน [Discord](https://discord.gg/EfhAApyK5p) ก่อนได้

Look here before you report a problem. Not sure that it is one? Ask on [Discord](https://discord.gg/EfhAApyK5p). [English is below](#known-problems-in-03).

## ปัญหาที่รู้แล้วในรุ่น 0.3

**ใช้รุ่น 0.1 อยู่:** รุ่นนั้นอัปเดตเองไม่ได้ ให้[ดาวน์โหลด 0.3](https://github.com/fourbite/qaraoke/releases/latest) มาวางทับเองหนึ่งครั้ง ถ้าใช้ 0.2 อยู่ แอปจะอัปเดตเป็น 0.3 เอง

บน Windows กด Ctrl ตรงที่หน้านี้เขียนว่า Cmd

| ปัญหา | ทำอย่างไรได้ตอนนี้ | แก้ในรุ่น |
|---|---|---|
| Windows เตือนก่อนเปิดตัวติดตั้ง | [ทำตามนี้](#windows-เตือนก่อนเปิดตัวติดตั้ง) | ยังไม่กำหนด |
| เพลงที่ชื่อขึ้นต้นด้วย เ แ โ ใ ไ ไปอยู่ท้ายรายการ | พิมพ์ชื่อเพลงเพื่อหา การค้นหาไม่มีปัญหานี้ | [0.4](https://github.com/fourbite/qaraoke/issues/218) |
| บางเพลงเครื่องดนตรีหายไป หรือเล่นผิดความเร็ว หรือถูกข้ามเพราะไม่มีดนตรีในไฟล์ ทั้งที่มี | ถ้าผิดแค่ความเร็ว กด Shift + ซ้าย หรือขวา แอปจำไว้ให้ ถ้าเครื่องดนตรีหายหรือเพลงถูกข้าม ยังไม่มีวิธี | [0.4](https://github.com/fourbite/qaraoke/issues/235) |
| เพลง NCN บางเพลงมีแต่ดนตรี เนื้อเพลงไม่ขึ้น พบน้อยมาก | กด Cmd + ขวา เพื่อไปเพลงถัดไป เนื้อเพลงในไฟล์ตั้งเวลาไว้หลังดนตรีจบ ตั้งแต่ 0.4 แอปจะข้ามไฟล์แบบนี้และบอกเหตุผล | [0.4](https://github.com/fourbite/qaraoke/issues/176) |
| กดซ้ายหรือขวาค้างที่ `ภาพพื้นหลัง` ในหน้าตั้งค่า พื้นหลังสลับไปมาเร็ว ๆ จนจอกะพริบ | กดทีละครั้ง อย่ากดค้าง | [0.4](https://github.com/fourbite/qaraoke/issues/243) |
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

### มือถือเปิดหน้าจองเพลงไม่ได้

ดูทีละข้อจากบนลงล่าง

| สาเหตุ | ทำอย่างไร |
|---|---|
| มือถือใช้ Wi-Fi อื่น หรือใช้เน็ตมือถือ | ต่อ Wi-Fi เดียวกับคอมพิวเตอร์ ถ้ายังเปิดไม่ได้ ปิดเน็ตมือถือชั่วคราว |
| ใช้ Wi-Fi สำหรับแขก ซึ่งมักกันไม่ให้อุปกรณ์เห็นกัน | ให้ทั้งมือถือและคอมพิวเตอร์ใช้ Wi-Fi หลักของบ้าน |
| เปิด VPN ในมือถือหรือคอมพิวเตอร์ | ปิด VPN ระหว่างปาร์ตี้ แล้วเปิดให้มือถือจองอีกครั้ง |
| macOS ถามว่าจะให้ Qaraoke รับการเชื่อมต่อเข้าไหม | กดอนุญาต ถ้ากดไม่อนุญาตไปแล้ว เปิดการตั้งค่าระบบ > เครือข่าย > ไฟร์วอลล์ > ตัวเลือก แล้วให้ Qaraoke รับการเชื่อมต่อเข้าได้ และดูว่าไม่ได้เปิด `กั้นการเชื่อมต่อเข้าทั้งหมด` |
| Windows ถามว่าจะให้ Qaraoke ใช้เครือข่ายไหม | กดอนุญาต ถ้ากดยกเลิกไปแล้ว เปิดความปลอดภัยของ Windows > ไฟร์วอลล์และการป้องกันเครือข่าย > อนุญาตให้แอปผ่านไฟร์วอลล์ แล้วติ๊ก Qaraoke ในช่องเครือข่ายส่วนตัว ถ้า Windows ตั้ง Wi-Fi ที่บ้านเป็นสาธารณะ ให้ติ๊กช่องสาธารณะด้วย อาจต้องใช้รหัสผ่านผู้ดูแลเครื่อง |
| บน Windows คอมพิวเตอร์ต่อเน็ตผ่านสวิตช์ของเครื่องเสมือน (`vEthernet`) อย่างเดียว | ต่อ Wi-Fi หรือสายแลนกับคอมพิวเตอร์โดยตรง |

การจองจากมือถือปิดทุกครั้งที่เปิดแอปใหม่ และเมื่อคอมพิวเตอร์หลุดจาก Wi-Fi เปิดอีกครั้งในหน้าตั้งค่า แล้วให้เพื่อนสแกนโค้ดใหม่

### ไมโครโฟน

แอปใช้ไมค์เมื่อคุณเลือกไมค์ในหน้าตั้งค่าเท่านั้น ตอนนั้น macOS จะถามครั้งเดียว พร้อมเหตุผลว่า
`Qaraoke ฟังเสียงร้องเฉพาะตอนเพลงเล่น ไม่บันทึกและไม่ส่งเสียงไปที่ไหน` ถ้าไม่อนุญาตก็ร้องได้เหมือนเดิม แค่ไม่มีคะแนน

- **เปลี่ยนใจทีหลังบน Mac:** เปิดการตั้งค่าระบบ > ความเป็นส่วนตัวและความปลอดภัย > ไมโครโฟน แล้วเปิดให้ Qaraoke ถ้ายังไม่ฟัง ปิดแอปแล้วเปิดใหม่
- **บน Windows:** ไม่มีคำถาม ถ้าแอปบอกว่าใช้ไมโครโฟนไม่ได้ เปิดการตั้งค่า > ความเป็นส่วนตัวและความปลอดภัย > ไมโครโฟน แล้วอนุญาตให้แอปบนเดสก์ท็อปใช้ไมค์

### ไม่ใช่บั๊ก แต่เจอบ่อย

| ที่เห็น | ทำอย่างไร |
|---|---|
| ไม่รู้ว่าใช้รุ่นไหนอยู่ | กด Cmd + , แล้วลงไปที่ `เกี่ยวกับ Qaraoke` ใกล้ท้ายสุด กด Enter เพื่อคัดลอกรุ่นและระบบ ถ้าไม่มีแถวนี้ คุณใช้รุ่น 0.1 อยู่ |
| แอปเป็นภาษาที่อ่านไม่ออก | กด Cmd + , เลื่อนไปที่ `ภาษา / Language` แล้วกดซ้ายหรือขวา |
| เนื้อเพลงมาก่อนเสียง เมื่อใช้ลำโพงไร้สาย | กด Cmd + , เลือก `จังหวะเนื้อเพลง` แล้วกด Enter จากนั้นกดซ้ายหรือขวาจนไฟกะพริบพร้อมเสียงกลอง แอปจำค่าแยกตามลำโพง |
| เสียงจากหูฟังหรือลำโพง Bluetooth ขาดหายไปได้นานถึงครึ่งวินาที โดยเฉพาะตอนที่เครื่องทำงานหนัก | ต่อลำโพงด้วยสาย หรือใช้ลำโพงในเครื่อง สองแบบนี้เสียงขาดได้เหมือนกันถ้าเครื่องทำงานหนักมาก แต่นาน ๆ ครั้ง |
| ตัวอักษรในเนื้อเพลงเพี้ยน | เปิดเพลงนั้น กด Cmd + I แล้วเลือกแบบอื่นใต้ `ตัวอักษร` |
| ปิดเสียงนำแล้วทำนองยังดัง หรือเครื่องดนตรีอื่นหายไป | เปิดเพลงนั้น กด Cmd + I แล้วเลือกช่องอื่นใต้ `เสียงนำ` |
| ร้องจบแล้วไม่มีคะแนน | เลือกไมค์ในหน้าตั้งค่า ดูว่า `คะแนน` เปิดอยู่ แล้วร้องจนจบเพลง เพลงที่ไม่มีเสียงนำจะไม่มีคะแนน |
| คะแนนต่ำทั้งที่ร้องถูก | คะแนนยังเป็นของทดลอง วางไมค์ให้ห่างจากลำโพง หรือเบาเสียงลำโพงลง |
| หูฟังไร้สายเสียงแย่ลงตอนใช้ไมค์ | เลือกไมค์ของเครื่องแทนไมค์ของหูฟัง |
| บางไฟล์ไม่ขึ้นในรายการเพลง | กด Cmd + E เพื่อดูไฟล์ที่ข้ามพร้อมเหตุผล แอปอ่าน `.kar` และเพลง NCN (`.mid` + `.lyr` + `.cur`) อ่าน EMK, MP3 และวิดีโอไม่ได้ |

## Known problems in 0.3

**You have 0.1?** It does not update itself. [Download 0.3](https://github.com/fourbite/qaraoke/releases/latest) once by hand and put it over the old one. If you have 0.2, the app gets 0.3 by itself.

On Windows, press Ctrl where this page says Cmd.

| Problem | What you can do now | Fixed in |
|---|---|---|
| Windows warns before it opens the setup | [Go on like this](#windows-warns-before-it-opens-the-setup) | Not planned yet |
| Songs that begin with เ, แ, โ, ใ or ไ stand at the end of the list | Type the title. The search finds them as always | [0.4](https://github.com/fourbite/qaraoke/issues/218) |
| In some songs, instruments are missing or the speed is wrong, or the song is skipped because there is no music in the file, although there is | When only the speed is wrong, press Shift + Left or Right, and the app remembers it. For missing instruments and a skipped song, nothing yet | [0.4](https://github.com/fourbite/qaraoke/issues/235) |
| A few NCN songs play, but their words never come. This is very rare | Press Cmd + Right for the next song. The file has its words after the end of the music. From 0.4 on, such a file is skipped, with the reason | [0.4](https://github.com/fourbite/qaraoke/issues/176) |
| With Left or Right held down on `Background picture` in the settings, the background goes back and forth so fast that the screen flickers | Press the key once, and do not hold it | [0.4](https://github.com/fourbite/qaraoke/issues/243) |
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

### A phone cannot open the page

Go through these from the top:

| Why | What to do |
|---|---|
| The phone is in another Wi-Fi, or uses mobile data | Connect it to the same Wi-Fi as the computer. Still nothing? Turn mobile data off for a moment |
| It is a Wi-Fi for guests, which often keeps devices apart | Put the phone and the computer into the main Wi-Fi of the home |
| A VPN is on, on the phone or the computer | Turn it off for the party, then turn phones on again |
| macOS asks whether Qaraoke may accept incoming connections | Click Allow. After a no, open System Settings > Network > Firewall > Options and let Qaraoke receive incoming connections. `Block all incoming connections` has to be off |
| Windows asks whether Qaraoke may use the network | Click Allow. After a no, open Windows Security > Firewall & network protection > Allow an app through firewall, and tick Qaraoke under Private. Tick Public too when Windows has your Wi-Fi at home as a public network. It may ask for the password of an administrator |
| On Windows, the only network of the computer goes through a switch for virtual machines (`vEthernet`) | Connect the computer itself to the Wi-Fi or a cable |

Phones are off each time the app starts, and when the computer leaves the Wi-Fi. Turn them on again in the settings, and let
your guests scan the new code.

### The microphone

The app uses a microphone only after you choose one in the settings. macOS then asks once, and gives the reason:
`Qaraoke listens to the singer only while a song plays. The sound is never saved or sent.` After a no you can sing as before,
only without a score.

- **To change a no on a Mac,** open System Settings > Privacy & Security > Microphone and turn Qaraoke on. If it still does not listen, end the app and open it again.
- **Windows does not ask.** When the app says that it may not use the microphone, open Settings > Privacy & security > Microphone and let desktop apps use it.

### Not a bug, but it comes up often

| What you see | What to do |
|---|---|
| You do not know which version you have | Press Cmd + , and go down to `About Qaraoke`, near the end. Enter copies the version and the system. If that row is not there, you have 0.1 |
| The app is in a language that you cannot read | Press Cmd + , and go down to `ภาษา / Language`, then press Left or Right |
| With a wireless speaker, the words come before the sound | Press Cmd + , and choose `Lyric timing`, then Enter. Press Left or Right until the light blinks with the drum. The app keeps this for each speaker |
| The sound of Bluetooth headphones or speakers stops for up to half a second, above all on a busy computer | Use a cable or the built-in speaker. On a very busy computer their sound can stop for a moment too, but rarely |
| The lyrics are garbled | Open the song, press Cmd + I and choose another one under `Text` |
| The melody plays on with the guide melody off, or another instrument is gone | Open the song, press Cmd + I and choose another channel under `Guide melody` |
| There is no score after a song | Choose a microphone in the settings, see that `Score` is on, and sing the song to its end. A song without a guide melody has no score |
| The score is low although you sang well | The score is an experiment. Keep the microphone away from the speaker, or turn the speaker down |
| A wireless headset sounds worse while its microphone is on | Choose the microphone of the computer instead |
| Some files are not in the list | Press Cmd + E to see the skipped files and why. The app reads `.kar` and NCN songs (`.mid` + `.lyr` + `.cur`). It does not read EMK, MP3 or video |

Screen readers are not tested yet: see [Accessibility](../ACCESSIBILITY.md). All open bugs are in the
[Bugs view](https://github.com/orgs/fourbite/projects/2/views/6) of the board.
