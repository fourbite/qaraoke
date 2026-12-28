import type { Release } from "@/release"

export type Language = "th" | "en"

export const otherLanguage = { th: "en", en: "th" } as const

type Text = { title: string; text: string }

/** Every text of the page. A text that is there in only one language is a type error. */
type Words = {
  languageName: string
  toContent: string
  navigation: string
  home: {
    title: string
    /** For search and for a link that somebody shares. */
    description: string
    heading: string
    subheading: string
    plain: string
  }
  download: {
    mac: string
    windows: string
    share: string
    firstVersion: string
    windowsLater: string
    linuxLater: string
    macNeeds: string
    windowsNeeds: string
    copied: string
    notCopied: string
  }
  pictures: {
    heading: string
    picker: Text
    stage: Text
    newYear: Text
  }
  why: { heading: string; opens: Text; thai: Text; sound: Text; party: Text }
  questions: {
    heading: string
    songs: Text
    cost: Text
    network: Text
    systems: Text
    /** The answer about systems from the release on that has a setup for Windows. */
    systemsWithWindows: string
    /** From 0.2 on, the app looks for newer versions. */
    networkWithUpdates: string
    sends: Text
  }
  links: {
    guide: string
    help: string
    problems: string
    discord: string
    source: string
    roadmap: string
  }
  guide: { title: string; description: string; contents: string }
  notFound: { title: string; text: string; home: string }
  sharePicture: string
}

export const words: Record<Language, Words> = {
  th: {
    languageName: "ไทย",
    toContent: "ข้ามไปที่เนื้อหา",
    navigation: "เมนู",
    home: {
      title: "Qaraoke คาราโอเกะที่บ้าน",
      description:
        "แอปคาราโอเกะสำหรับปาร์ตี้ที่บ้าน เปิดแล้วร้องได้เลย ฟรี โอเพนซอร์ส และไม่ต้องต่อเน็ต",
      heading: "คาราโอเกะที่บ้าน",
      subheading: "เปิดแล้วร้องได้เลย",
      plain: "ฟรี โอเพนซอร์ส ร้องได้โดยไม่ต้องต่อเน็ต และไม่มีเพลงลิขสิทธิ์มาให้",
    },
    download: {
      mac: "ดาวน์โหลดสำหรับ Mac",
      windows: "ดาวน์โหลดสำหรับ Windows",
      share: "ส่งลิงก์ไปที่คอมพิวเตอร์",
      firstVersion: "รุ่นแรกกำลังจะมา",
      windowsLater: "มาในรุ่น 0.2",
      linuxLater: "มาในรุ่น 1.0",
      macNeeds: "ชิป Apple, macOS 12 ขึ้นไป",
      windowsNeeds: "Windows 11",
      copied: "คัดลอกลิงก์แล้ว",
      notCopied: "ส่งลิงก์ไม่ได้ เปิด qaraoke.fourbite.dev ในคอมพิวเตอร์ได้เลย",
    },
    pictures: {
      heading: "หน้าตาของแอป",
      picker: {
        title: "ค้นเพลง",
        text: "หน้าค้นเพลง มีช่องค้นหาอยู่บนสุด รายการเพลงอยู่ซ้าย คิวอยู่ขวา และเพลงที่กำลังร้องอยู่ล่างสุด",
      },
      stage: {
        title: "ร้อง",
        text: "หน้าร้อง เนื้อเพลงตัวใหญ่อยู่กลางจอ บรรทัดถัดไปเป็นสีเทา และมีจุดนับให้เข้าเพลง",
      },
      newYear: {
        title: "ปีใหม่",
        text: "เวลาที่เหลือที่มุมจอ เลข 10 เต็มจอ และคำว่าสวัสดีปีใหม่ 2570 กับพลุ",
      },
    },
    why: {
      heading: "ทำไมต้อง Qaraoke",
      opens: {
        title: "เปิดบน Mac ได้ทันที",
        text: "Apple ตรวจแอปแล้ว จึงไม่มีคำเตือน ไม่ต้องสมัครบัญชี และไม่ต้องตั้งค่าอะไร",
      },
      thai: {
        title: "ภาษาไทยอย่างที่ควรเป็น",
        text: "สระและวรรณยุกต์เปลี่ยนสีพร้อมกับพยัญชนะ ไม่แยกกัน",
      },
      sound: {
        title: "มีเสียงดนตรีมาในแอป",
        text: "เครื่องดนตรีอยู่ในแอปแล้ว ไม่ต้องไปหาไฟล์เสียงเอง",
      },
      party: {
        title: "ทำมาเพื่อปาร์ตี้",
        text: "ต่อคิวเพลงได้ระหว่างที่มีคนร้อง มีเวลาพักระหว่างเพลง และนับถอยหลังปีใหม่ให้",
      },
    },
    questions: {
      heading: "คำถามที่ถามบ่อย",
      songs: {
        title: "มีเพลงมาให้ไหม",
        text: "มี Auld Lang Syne ให้ลองร้องหนึ่งเพลง ไม่มีเพลงลิขสิทธิ์มาให้ แอปใช้กับไฟล์เพลงที่คุณมีสิทธิ์ใช้อยู่แล้ว คือไฟล์ .kar และเพลง NCN (.mid + .lyr + .cur)",
      },
      cost: {
        title: "ราคาเท่าไร",
        text: "ฟรี และเป็นโอเพนซอร์ส ใครก็อ่านโค้ดได้",
      },
      network: {
        title: "ต้องต่อเน็ตไหม",
        text: "ใช้เน็ตตอนดาวน์โหลดเท่านั้น ตอนร้องไม่ต้องใช้",
      },
      systems: {
        title: "ใช้กับ Windows และ Linux ได้ไหม",
        text: "ยังไม่ได้ Windows มาในรุ่น 0.2 และ Linux มาในรุ่น 1.0",
      },
      systemsWithWindows: "Windows 11 ใช้ได้แล้ว ส่วน Linux มาในรุ่น 1.0",
      networkWithUpdates:
        "ตอนร้องไม่ต้องใช้ ใช้เน็ตตอนดาวน์โหลด และตอนที่แอปถาม GitHub ว่ามีรุ่นใหม่ไหม ซึ่งปิดได้ในหน้าตั้งค่า",
      sends: {
        title: "แอปส่งข้อมูลอะไรออกไปบ้าง",
        text: "ไม่ส่งอะไรเลย ถ้ามีปัญหา คุณเป็นคนเลือกเองว่าจะส่งรายงานไหม หน้าเว็บนี้ก็ไม่มีคุกกี้และไม่ติดตามใคร",
      },
    },
    links: {
      guide: "คู่มือ",
      help: "ช่วยเหลือ",
      problems: "ปัญหาที่รู้แล้ว",
      discord: "Discord",
      source: "ซอร์สโค้ด",
      roadmap: "แผนงาน",
    },
    guide: {
      title: "คู่มือ Qaraoke",
      description: "จากดาวน์โหลดถึงร้องทั้งงาน อ่านจบในไม่กี่นาที",
      contents: "ในหน้านี้",
    },
    notFound: {
      title: "ไม่พบหน้านี้",
      text: "ลิงก์อาจพิมพ์ผิด หรือหน้านี้ย้ายไปแล้ว",
      home: "ไปหน้าแรก",
    },
    sharePicture: "ไมโครโฟนสีเหลือง ชื่อ Qaraoke และคำว่าคาราโอเกะที่บ้าน",
  },
  en: {
    languageName: "English",
    toContent: "Skip to the content",
    navigation: "Menu",
    home: {
      title: "Qaraoke, karaoke at home",
      description:
        "Karaoke for a party at home. Open it and sing. Free, open source, and it needs no network.",
      heading: "Karaoke at home",
      subheading: "Open it and sing",
      plain: "Free, open source and offline, with no commercial songs in it",
    },
    download: {
      mac: "Download for Mac",
      windows: "Download for Windows",
      share: "Send the link to your computer",
      firstVersion: "The first version is on its way",
      windowsLater: "Comes with 0.2",
      linuxLater: "Comes with 1.0",
      macNeeds: "Apple silicon, macOS 12 or later",
      windowsNeeds: "Windows 11",
      copied: "Link copied",
      notCopied:
        "The link could not be sent. Open qaraoke.fourbite.dev on your computer",
    },
    pictures: {
      heading: "What it looks like",
      picker: {
        title: "Find a song",
        text: "The picker in Thai: the search at the top, the songs on the left, the queue on the right, and the song that is on at the bottom",
      },
      stage: {
        title: "Sing",
        text: "The stage with Thai lyrics: large words in the middle, the next line in grey, and a dot that counts the singer in",
      },
      newYear: {
        title: "New year",
        text: "The time that is left in a corner, a 10 that fills the screen, and Happy New Year 2570 in Thai with fireworks",
      },
    },
    why: {
      heading: "Why Qaraoke",
      opens: {
        title: "It opens at once on a Mac",
        text: "Apple has checked the app, so there is no warning, no account and nothing to set up",
      },
      thai: {
        title: "Thai as it should be",
        text: "Vowels and tone marks change colour together with their letter",
      },
      sound: {
        title: "Sound right away",
        text: "The instruments are inside. Nobody has to look for a sound file",
      },
      party: {
        title: "Made for a party",
        text: "The next song waits while somebody sings, there is a break between two songs, and it counts down to the new year",
      },
    },
    questions: {
      heading: "Questions",
      songs: {
        title: "Are there songs in it?",
        text: "One to try, Auld Lang Syne, and no commercial songs. It plays files that you already have the right to use: .kar files, and NCN songs (.mid + .lyr + .cur)",
      },
      cost: {
        title: "What does it cost?",
        text: "Nothing. It is open source too, so everyone can read the code",
      },
      network: {
        title: "Does it need a network?",
        text: "Only to download it. Singing needs none",
      },
      systems: {
        title: "What about Windows and Linux?",
        text: "Not yet. Windows comes with 0.2, and Linux with 1.0",
      },
      systemsWithWindows: "It is there for Windows 11. Linux comes with 1.0",
      networkWithUpdates:
        "Singing needs none. You need it for the download, and the app asks GitHub for newer versions. You can turn that off in the settings",
      sends: {
        title: "What does it send?",
        text: "Nothing. When something is wrong, you decide whether to send a report. This page has no cookies and follows nobody either",
      },
    },
    links: {
      guide: "Guide",
      help: "Get help",
      problems: "Known problems",
      discord: "Discord",
      source: "Source code",
      roadmap: "Roadmap",
    },
    guide: {
      title: "How to use Qaraoke",
      description:
        "From the download to a whole evening of songs, in a few minutes of reading",
      contents: "On this page",
    },
    notFound: {
      title: "This page is not here",
      text: "The link may have a mistake in it, or the page has moved",
      home: "Go to the first page",
    },
    sharePicture:
      "A yellow microphone, the name Qaraoke and the words Karaoke at home",
  },
}

/** The questions with the answers that are right for the release that is out. The setup for Windows came with 0.2. */
export function questionsFor(
  language: Language,
  release: Release | null
): Array<Text> {
  const text = words[language].questions
  const { songs, cost, network, systems, sends } = text
  if (!release?.windows) return [songs, cost, network, systems, sends]
  return [
    songs,
    cost,
    { ...network, text: text.networkWithUpdates },
    { ...systems, text: text.systemsWithWindows },
    sends,
  ]
}
