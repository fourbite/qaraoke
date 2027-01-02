export type Language = "th" | "en"

/** Every text of the page. A text that is there in only one language is a type error. */
export type Words = {
  language: Language
  title: string
  search: string
  loading: string
  songs: string
  queue: string
  /** Read out after the name of a song that can be added. */
  add: string
  /** The song of the row is on its way into the queue. */
  adding: string
  onStage: string
  place: (place: number) => string
  yourTurn: string
  youAreNext: string
  yourTurnSoon: string
  yourPlace: (place: number) => string
  moreSongs: (count: number) => string
  noSongs: { title: string; text: string }
  notFound: { title: string; text: string }
  emptyQueue: { title: string; text: string }
  takeBack: string
  takeBackSong: (title: string) => string
  name: {
    question: string
    why: string
    label: string
    singAs: string
    change: string
    addAndSing: string
    /** The same when it goes with a message. */
    whyToSend: string
    send: string
    save: string
    cancel: string
  }
  /** For what a plugin has here. */
  message: {
    label: string
    send: string
    /** It is on its way. */
    sending: string
    sent: string
  }
  /** Nothing works, and why. */
  trouble: { away: string; ended: string; phones: string }
  /** A tap did not work, and why. */
  notice: {
    notAdded: string
    notTakenBack: string
    gone: string
    songs: string
    often: string
    name: string
    closed: string
    unread: string
    notSent: string
    wait: (seconds: number) => string
  }
}

const th: Words = {
  language: "th",
  title: "จองเพลง - Qaraoke",
  search: "ชื่อเพลง นักร้อง หรือเนื้อเพลง",
  loading: "กำลังโหลด",
  songs: "เพลง",
  queue: "คิว",
  add: "จองเพลงนี้",
  adding: "กำลังจอง",
  onStage: "กำลังร้อง",
  place: (place) => `คิวที่ ${place}`,
  yourTurn: "ถึงคิวคุณแล้ว",
  youAreNext: "เพลงต่อไปเป็นของคุณ",
  yourTurnSoon: "ใกล้ถึงคิวคุณแล้ว",
  yourPlace: (place) => `เพลงของคุณอยู่คิวที่ ${place}`,
  moreSongs: (count) => `นี่คือ ${count} เพลงแรก พิมพ์เพิ่มเพื่อหาเพลงอื่น`,
  noSongs: {
    title: "ยังไม่มีเพลง",
    text: "เพิ่มโฟลเดอร์เพลงที่คอมพิวเตอร์ก่อน",
  },
  notFound: {
    title: "ไม่พบเพลงนี้",
    text: "ลองพิมพ์แค่บางคำ หรือชื่อนักร้อง",
  },
  emptyQueue: {
    title: "ยังไม่มีใครจองเพลง",
    text: "แตะเพลงไหนก็ได้เพื่อเริ่ม",
  },
  takeBack: "เอาออก",
  takeBackSong: (title) => `เอาออก ${title}`,
  name: {
    question: "คุณชื่ออะไร",
    why: "ชื่อนี้จะขึ้นจอเมื่อถึงคิวคุณ",
    label: "ชื่อ",
    singAs: "ร้องในชื่อ",
    change: "เปลี่ยน",
    addAndSing: "จองเพลง",
    whyToSend: "ชื่อนี้จะไปพร้อมกับปุ่มหรือข้อความที่คุณส่ง",
    send: "ส่ง",
    save: "ใช้ชื่อนี้",
    cancel: "ยกเลิก",
  },
  message: {
    label: "เขียนข้อความ",
    send: "ส่ง",
    sending: "กำลังส่ง",
    sent: "ส่งแล้ว",
  },
  trouble: {
    away: "ติดต่อคอมพิวเตอร์ไม่ได้ กำลังลองใหม่อัตโนมัติ",
    ended: "ลิงก์นี้ใช้ไม่ได้แล้ว สแกน QR ที่จออีกครั้ง",
    phones: "มือถือเชื่อมต่อเต็มแล้ว กำลังลองใหม่อัตโนมัติ",
  },
  notice: {
    notAdded: "ยังไม่ได้จอง แตะเพลงอีกครั้ง",
    notTakenBack: "ยังไม่ได้เอาเพลงออก แตะเอาออกอีกครั้ง",
    gone: "เพลงนี้ไม่มีแล้ว ลองเพลงอื่น",
    songs: "มีเพลงรอร้องเต็มแล้ว รอให้ได้ร้องก่อนค่อยจองเพิ่ม",
    often: "เมื่อกี้มีคนใช้พร้อมกันเยอะ เลยยังไม่สำเร็จ ลองอีกครั้ง",
    name: "ชื่อนี้ใช้ไม่ได้ ลองชื่ออื่น",
    closed: "ยังไม่ได้ส่ง เพราะส่วนนี้ปิดไปแล้ว",
    unread: "ข้อความหรือชื่อนี้ใช้ไม่ได้ ลองเขียนใหม่",
    notSent: "อาจยังส่งไม่ถึง ลองอีกครั้ง",
    wait: (seconds) => `ส่งได้อีกครั้งใน ${seconds} วินาที`,
  },
}

const en: Words = {
  language: "en",
  title: "Pick a song - Qaraoke",
  search: "Song, artist or lyrics",
  loading: "Loading",
  songs: "Songs",
  queue: "Queue",
  add: "Add to the queue",
  adding: "Adding",
  onStage: "On stage",
  place: (place) => `No. ${place}`,
  yourTurn: "It is your turn",
  youAreNext: "You are next",
  yourTurnSoon: "Almost your turn",
  yourPlace: (place) => `Your song is no. ${place} in the queue`,
  moreSongs: (count) =>
    `These are the first ${count} songs. Type more to find others`,
  noSongs: {
    title: "No songs yet",
    text: "Add a folder with songs on the computer first",
  },
  notFound: {
    title: "No song found",
    text: "Try only some of the words, or the artist",
  },
  emptyQueue: {
    title: "Nobody is waiting",
    text: "Tap any song to start",
  },
  takeBack: "Remove",
  takeBackSong: (title) => `Remove ${title}`,
  name: {
    question: "What is your name?",
    why: "It is on the screen when it is your turn",
    label: "Name",
    singAs: "You sing as",
    change: "Change",
    addAndSing: "Add the song",
    whyToSend: "It goes along with what you send",
    send: "Send",
    save: "Use this name",
    cancel: "Cancel",
  },
  message: {
    label: "Write a message",
    send: "Send",
    sending: "Sending",
    sent: "Sent",
  },
  trouble: {
    away: "Cannot reach the computer. Trying again automatically",
    ended:
      "This link does not work any more. Scan the QR code on the screen again",
    phones: "Too many phones are here already. Trying again automatically",
  },
  notice: {
    notAdded: "The song was not added. Tap it again",
    notTakenBack: "The song is still in the queue. Tap Remove again",
    gone: "This song is gone. Try another one",
    songs: "Enough songs are waiting already. Sing first, then add more",
    often: "Too much was going on, so that did not work. Try again",
    name: "This name does not work. Try another one",
    closed: "This is off now, so nothing was sent",
    unread: "This text or your name does not work. Try other words",
    notSent: "That may not have been sent. Try again",
    wait: (seconds) =>
      seconds === 1
        ? "You can send again in 1 second"
        : `You can send again in ${seconds} seconds`,
  },
}

export const words: Record<Language, Words> = { th, en }

/** Thai on a phone in Thai, and English on every other, as in the app. */
export function languageOf(phone: string): Language {
  return /^th\b/i.test(phone) ? "th" : "en"
}
