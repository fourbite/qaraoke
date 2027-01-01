import type { StageKey, StepName } from "@/night"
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
  }
  night: {
    sing: string
    stop: string
    scroll: string
    december: string
    january: string
    /** The name of the list of steps, for a screen reader. */
    steps: string
    inGuide: string
    /** The app speaks only Thai before that version. */
    languageLater: string | null
    step: Record<StepName, Text>
    /** Under the heading of the stage, next to the name of each key. */
    keys: Record<StageKey, string>
  }
  /** What the television shows. These are the texts of the app, from `crates/qaraoke/src/words.rs`. */
  screens: {
    search: string
    noSongs: string
    tryDemo: string
    addFolder: string
    queue: string
    emptyQueue: string
    scanning: (songs: number) => string
    added: (songs: number) => string
    /** Made up, like every song and singer here. */
    typed: Array<string>
    chosen: [title: string, artist: string]
    others: Array<[title: string, artist: string]>
    stage: [line: string, next: string]
    key: (semitones: string) => string
    speed: (percent: number) => string
    guide: (isOn: boolean) => string
    nextSong: string
    startNow: string
    wait: string
    happyNewYear: string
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
  questions: {
    heading: string
    songs: Text
    television: Text
    microphone: Text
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
    },
    night: {
      sing: "ลองร้องตรงนี้เลย",
      stop: "หยุด",
      scroll: "เลื่อนลงดูวิธีใช้",
      december: "ธันวาคม",
      january: "มกราคม",
      steps: "วิธีใช้ ตั้งแต่หนึ่งทุ่มถึงเที่ยงคืน",
      inGuide: "อ่านต่อในคู่มือ",
      languageLater: null,
      step: {
        start: {
          title: "เปิดแอปแล้วกด Enter",
          text: "มีเพลงให้ลองร้องทันทีหนึ่งเพลง ไม่ต้องสมัครบัญชี และไม่ต้องตั้งค่าอะไร",
        },
        songs: {
          title: "ใส่เพลงของคุณ",
          text: "เลือกโฟลเดอร์เพลงครั้งเดียว เพลงที่เจอแล้วร้องได้เลย ไม่ต้องรอ",
        },
        find: {
          title: "พิมพ์หาเพลง",
          text: "ชื่อเพลง นักร้อง หรือรหัสก็ได้ มีคนร้องอยู่ก็หาเพลงต่อไปไว้ก่อนได้",
        },
        sing: {
          title: "คีย์สูงไป ลดได้กลางเพลง",
          text: "ลองกดปุ่มข้างล่างนี้ แล้วดูบนจอ",
        },
        break: {
          title: "ส่งไมค์ให้คนต่อไป",
          text: "จบเพลงแล้วมีเวลาพัก 10 วินาที พร้อมก็เริ่มเลย ยังไม่พร้อมก็ให้รอ",
        },
        count: {
          title: "แล้วทั้งบ้านก็นับถอยหลัง",
          text: "คืนวันที่ 31 ธันวาคม ขึ้นให้เอง และกดปุ่มนี้ดูก่อนเมื่อไรก็ได้",
        },
        midnight: {
          title: "คืนนี้ร้องกันที่บ้าน",
          text: "ไม่เสียเงิน ไม่ต้องใช้เน็ต มีทีวีกับคนที่บ้านก็ร้องได้",
        },
      },
      keys: {
        up: "สูงขึ้น",
        down: "ต่ำลง",
        slower: "ช้าลง",
        guide: "เสียงนำ",
      },
    },
    screens: {
      search: "พิมพ์ชื่อเพลง นักร้อง เนื้อเพลง หรือรหัสเพลง",
      noSongs: "ยังไม่มีเพลง เพิ่มโฟลเดอร์เพลงของคุณ",
      tryDemo: "ลองร้อง Auld Lang Syne",
      addFolder: "เพิ่มโฟลเดอร์",
      queue: "คิว",
      emptyQueue: "ยังไม่มีเพลงในคิว",
      scanning: (songs) => `กำลังหาเพลง พบแล้ว ${songs} เพลง`,
      added: (songs) => `เพิ่มแล้ว ${songs} เพลง`,
      typed: ["ก", "๋", "ว", "ย"],
      chosen: ["ก๋วยเตี๋ยวใต้แสงจันทร์", "วงปิ่นโต"],
      others: [
        ["ก๋วยเตี๋ยวเรือ", "น้ำผึ้ง ใจดี"],
        ["คืนเดือนหงาย", "สมชาย ริมน้ำ"],
        ["ดาวบนดิน", "วงปิ่นโต"],
        ["ที่บ้านมีน้ำใส", "ผู้ใหญ่ เก็บดาว"],
        ["ฝนพรำ", "สมชาย ริมน้ำ"],
        ["ลมหนาว", "มาลี"],
      ],
      stage: ["ผู้ใหญ่นั่งปิ่นโต เก็บดาว", "ก๋วยเตี๋ยวชามโตรอเราอยู่"],
      key: (semitones) => `คีย์ ${semitones}`,
      speed: (percent) => `ความเร็ว ${percent}%`,
      guide: (isOn) => `เสียงนำ ${isOn ? "เปิด" : "ปิด"}`,
      nextSong: "เพลงต่อไป",
      startNow: "เริ่มเลย",
      wait: "รอก่อน",
      happyNewYear: "สวัสดีปีใหม่",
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
    questions: {
      heading: "คำถามที่ถามบ่อย",
      songs: {
        title: "มีเพลงมาให้ไหม",
        text: "มี Auld Lang Syne ให้ลองร้องหนึ่งเพลง ไม่มีเพลงลิขสิทธิ์มาให้ แอปใช้กับไฟล์เพลงที่คุณมีสิทธิ์ใช้อยู่แล้ว คือไฟล์ .kar และเพลง NCN (.mid + .lyr + .cur)",
      },
      television: {
        title: "ต่อทีวียังไง",
        text: "ต่อคอมพิวเตอร์เข้ากับทีวี แล้วเปิดแอปเต็มจอ ไม่ต้องลงอะไรในทีวี",
      },
      microphone: {
        title: "ต้องมีไมค์ไหม",
        text: "ไม่ต้อง ร้องสดได้เลย ถ้าจะใช้ไมค์ ให้ต่อเข้าลำโพงโดยตรง แอปไม่ส่งเสียงไมค์ออกลำโพงให้ แต่ฟังแล้วให้คะแนนไว้เล่นสนุก ๆ ได้",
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
        text: "ไม่ส่งอะไรมาให้เรา ถ้าเปิดให้มือถือจองเพลง มือถือใน Wi-Fi บ้านที่มีโค้ดจะเห็นรายชื่อเพลงและคิว ถ้ามีปัญหา คุณเป็นคนเลือกเองว่าจะส่งรายงานไหม หน้าเว็บนี้ก็ไม่มีคุกกี้และไม่ติดตามใคร",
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
    sharePicture:
      "ทั้งบ้านกับแมวร้องเพลงหน้าทีวี บนจอมีคำว่าคาราโอเกะที่บ้านที่ร้องไปแล้วครึ่งหนึ่ง",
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
    },
    night: {
      sing: "Sing a few lines here",
      stop: "Stop",
      scroll: "Scroll down for how it works",
      december: "December",
      january: "January",
      steps: "How to use it, from seven to midnight",
      inGuide: "More in the guide",
      languageLater: "Version 0.1 speaks only Thai. English comes with 0.2.",
      step: {
        start: {
          title: "Open it and press Enter",
          text: "There is a song to try right away, with no account and nothing to set up",
        },
        songs: {
          title: "Add your songs",
          text: "Choose the folder once, and sing each song as soon as it is found",
        },
        find: {
          title: "Type to find a song",
          text: "By its title, its singer or its code, also while somebody else sings",
        },
        sing: {
          title: "Too high? Lower the key while you sing",
          text: "Press these keys and look at the television",
        },
        break: {
          title: "Pass the microphone",
          text: "There are 10 seconds between two songs. Start at once, or let it wait",
        },
        count: {
          title: "Then everybody counts down",
          text: "It comes up by itself on 31 December. These keys show it at any time",
        },
        midnight: {
          title: "Sing at home tonight",
          text: "It costs nothing. A television and the people at home are enough",
        },
      },
      keys: {
        up: "Higher",
        down: "Lower",
        slower: "Slower",
        guide: "Guide melody",
      },
    },
    screens: {
      search: "Type a song, a singer, some lyrics or a song code",
      noSongs: "No songs yet. Add the folder with your songs",
      tryDemo: "Try singing Auld Lang Syne",
      addFolder: "Add a folder",
      queue: "Queue",
      emptyQueue: "No songs in the queue yet",
      scanning: (songs) => `Looking for songs, ${songs} so far`,
      added: (songs) => `Added ${songs} songs`,
      typed: ["m", "o", "o", "n"],
      chosen: ["Moon on the Balcony", "The Lunch Boxes"],
      others: [
        ["Moon River Bank", "The Neighbours"],
        ["Paper Boats", "The Neighbours"],
        ["Rain on Tin Roofs", "Somchai Riverside"],
        ["Stars on the Ground", "The Lunch Boxes"],
        ["Clear Water at Home", "Honey Goodheart"],
        ["Cold Wind", "Malee"],
      ],
      stage: ["Rice is ready, take a seat", "Leave a star or two for me"],
      key: (semitones) => `Key ${semitones}`,
      speed: (percent) => `Speed ${percent}%`,
      guide: (isOn) => `Guide melody ${isOn ? "on" : "off"}`,
      nextSong: "Next song",
      startNow: "Start now",
      wait: "Wait",
      happyNewYear: "Happy New Year",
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
    questions: {
      heading: "Questions",
      songs: {
        title: "Are there songs in it?",
        text: "One to try, Auld Lang Syne, and no commercial songs. It plays files that you already have the right to use: .kar files, and NCN songs (.mid + .lyr + .cur)",
      },
      television: {
        title: "How do I get it on a television?",
        text: "Connect the computer to it, and let the app fill the screen. There is nothing to install on the television",
      },
      microphone: {
        title: "Do I need a microphone?",
        text: "No, just sing. If you use one, connect it to the speaker. The app does not play the sound of a microphone, but it can listen to one and give you a score for fun",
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
        text: "Nothing to us. While you let phones add songs, the ones in your Wi-Fi that have the code see your songs and the queue. When something is wrong, you decide whether to send a report. This page has no cookies and follows nobody either",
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
      "A family and a cat sing in front of the television. On it, Karaoke at home is half sung",
  },
}

/** Whether the version that is out speaks English. Both came with 0.2. */
export function speaksEnglish(release: Release | null) {
  return Boolean(release?.windows)
}

/** The questions with the answers that are right for the release that is out. The setup for Windows came with 0.2. */
export function questionsFor(
  language: Language,
  release: Release | null
): Array<Text> {
  const text = words[language].questions
  const { songs, television, microphone, cost, network, systems, sends } = text
  const always = [songs, television, microphone, cost]
  if (!release?.windows) return [...always, network, systems, sends]
  return [
    ...always,
    { ...network, text: text.networkWithUpdates },
    { ...systems, text: text.systemsWithWindows },
    sends,
  ]
}
