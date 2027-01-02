# ทำเวทีของตัวเอง · A stage of your own

โฟลเดอร์นี้คือเวทีที่ใช้ได้แล้ว ก๊อปไปแก้เป็นของตัวเองได้เลย ใช้แค่โปรแกรมเขียนข้อความกับ Qaraoke รุ่น 0.5 ขึ้นไป
ถ้าไม่เขียนโค้ด ให้ส่ง [หน้านี้](for-an-ai-helper.md) ให้ AI ช่วยทำ แล้วบอกว่าอยากได้เวทีแบบไหน

This folder is a stage that works. Copy it and make it yours. It needs nothing but an editor and Qaraoke 0.5 or later.

![The stage of this folder: a river at night, with floats, lanterns and lamps](../../docs/images/start-here.png)

| File | |
|---|---|
| `plugin.json` | What it is called, who made it, and what it asks the person who uses it |
| `script.js` | The stage. A little of everything that a script can do |
| `krathong.png` | A picture that the stage draws |
| `qaraoke.d.ts` | For your editor, which then knows every word and its limits. VS Code needs nothing else |
| `for-an-ai-helper.md` | A page to hand to an AI helper |

The last two and this page stay out of the package that you give to others.

## ถ้าไม่เขียนโค้ด

1. ก๊อปโฟลเดอร์นี้ไปไว้ที่ไหนก็ได้ แล้วตั้งชื่อใหม่
2. ส่งไฟล์ `for-an-ai-helper.md` ให้ AI พร้อมบอกว่าอยากได้เวทีแบบไหน เช่น “อยากได้เวทีที่มีชิงช้าสวรรค์หมุนช้า ๆ”
3. เอา `plugin.json` กับ `script.js` ที่ได้มาวางทับของเดิม แล้วทำตามข้อ 2 และ 3 ข้างล่าง ถ้าขึ้นว่าผิดตรงไหน ก๊อปข้อความนั้นส่งให้ AI แก้

## Step by step

**Where `qaraoke` is:** on macOS write `/Applications/Qaraoke.app/Contents/MacOS/qaraoke`, on Linux the name of the AppImage, and on
Windows `& "$env:LOCALAPPDATA\dev.fourbite.qaraoke\current\qaraoke.exe"` in PowerShell, with `| Out-Host` at the end of the line, so
that it waits for the answer.

**1. Copy this folder,** and give the copy a name of its own:

```sh
git clone --depth 1 https://github.com/fourbite/qaraoke
cp -R qaraoke/plugins/start-here my-stage
```

Without Git, take the folder out of [the zip of Qaraoke](https://github.com/fourbite/qaraoke/archive/refs/heads/main.zip).

**2. Look at it while you change it.** Enter sings a song that comes with Qaraoke.

```sh
qaraoke --try my-stage
```

Open `script.js`, change `MOON` to another colour, and save. The stage has it within a second. When something is wrong, the
window and the terminal say what it is, in which file and line, and how to put it right. The stage from
before goes on until then, unless the mistake only comes later in the song.

This has a library of its own. Your songs, your settings and a party that is going on stay as they are.

**3. See whether all of it fits.** This plays a whole song to your stage, without a window:

```sh
qaraoke --check my-stage
```

It says for each limit how much you use of it, and ends with an error when something does not fit. An answer can take longer on
a slow computer than on yours, so stay well below the limits for the time.

**4. Make the file to give to others:**

```sh
qaraoke --pack my-stage
```

Now `my-stage.qaraoke` lies beside the folder. Everybody can add it in the settings of Qaraoke. Before that, give it an `id` of its own in
`plugin.json`, which is also the name of the file: another package with the same `id` is another version of it.

## Where to go from here

- Take away what you do not need. A part that is not in the list any more is gone
- Draw one thing, save, look, and draw the next one
- [Every word of a script](../../docs/plugins.md#a-script), with an example for each
- [What looks right in Qaraoke](for-an-ai-helper.md#what-looks-right-in-qaraoke)
