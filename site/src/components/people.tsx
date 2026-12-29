/**
 * Everybody in the living room, seen from behind: an uncle in an undershirt who sings, an aunt who dances ramwong, a
 * grandmother who claps, a girl who films with her phone, a kid on the sofa, and the cat, which does not like it. All of
 * it is flat, without blur or shadow. How they move is in `night.css`.
 */

/** One shape twice: lit from the television, and dark in front of it, a little lower. */
function Lit({ children, up = 5 }: { children: React.ReactNode; up?: number }) {
  return (
    <>
      <g className="edge" transform={`translate(0 ${-up})`}>
        {children}
      </g>
      <g className="solid">{children}</g>
    </>
  )
}

function Uncle() {
  return (
    <g transform="translate(206 128)">
      <g className="who uncle">
        <Lit>
          <path d="M-57 26-128 6" className="limb" />
          <path d="M-128 6-172-46" className="limb" />
          <path d="M-190-86c4-4 8-3 9 2l4 18 1-24c0-6 8-6 9 0l1 24 6-20c2-5 9-3 8 3l-5 24 9-7c5-3 9 2 6 6-9 14-14 26-27 28-15 1-22-10-22-24-1-12-2-24 1-30Z" />
          <path d="M55 28 112 78" className="limb" />
          <path d="M112 78 66-14" className="limb" />
          <path d="M-30 2-60 20C-72 70-104 116-100 190c2 60 22 88 28 120V800H78V310c4-54 12-104 4-156C76 96 64 52 56 20L30 2Z" />
          <path d="M-18-20h36v30h-36z" />
          <ellipse cx="0" cy="-50" rx="37" ry="42" />
          <circle cx="-38" cy="-46" r="8" />
          <circle cx="38" cy="-46" r="8" />
          <circle cx="62" cy="-20" r="18" />
          <path d="m50-34 14-34 14 6-12 34Z" />
          <circle cx="75" cy="-76" r="15" />
        </Lit>
        <path
          className="tone2"
          d="M-30 2-60 20C-72 70-104 116-100 190c2 60 22 88 28 120V800H78V310c4-54 12-104 4-156C76 96 64 52 56 20L30 2C22 34-22 34-30 2Z"
        />
        <path
          className="tone0"
          d="M-38-54C-42-22-24-9 0-9s42-13 38-45C28-40-28-40-38-54Z"
        />
        <path
          className="cable"
          d="M62-2c14 60 60 70 50 150-6 56 40 80 60 170"
        />
      </g>
    </g>
  )
}

function Aunt() {
  return (
    <g transform="translate(1290 140)">
      <g className="who aunt">
        <Lit>
          <path d="M-46 30-108-2" className="limb thin" />
          <path d="M-108-2-96-66" className="limb thin" />
          <path d="M-106-62c-2-16-12-28-32-34-6-2-5-9 1-9 22 0 38 10 46 26 6 12 3 24-6 26-5 0-8-3-9-9Z" />
          <path d="M48 32 104 62" className="limb thin" />
          <path d="M104 62 146 10" className="limb thin" />
          <path d="M136 14c4-16 16-26 36-28 6-1 8 6 2 8-10 4-16 12-18 22-2 12-10 16-17 12-4-3-5-8-3-14Z" />
          <path d="M-28 6-54 24c-10 50-14 96-24 146-6 40-10 80-12 120V800H92V290c-4-46-10-96-22-136C62 108 60 60 52 24L28 6Z" />
          <path d="M-14-20h28v32h-28z" />
          <path d="M-8-104c10-10 28-8 34 4 14-2 24 12 20 24 10 8 10 24-1 31 0 13-14 21-26 16-9 8-24 8-32 0-13 5-27-4-26-17-11-8-11-24 0-31-4-14 8-27 21-25 2-1 6-2 10-2Z" />
        </Lit>
        <path
          className="tone2"
          d="M-28 6-54 24c-10 50-14 96-24 146H76C62 108 60 60 52 24L28 6C16 26-14 26-28 6Z"
        />
        <path className="lines" d="M-70 196H80M-74 218H84M-78 240H88" />
      </g>
    </g>
  )
}

function Grandma() {
  return (
    <g transform="translate(486 216)">
      <g className="who">
        <Lit>
          <path d="M-54 22-64-40" className="limb thin" />
          <path d="M-74-48c-3-14 2-34 8-42 4-4 9-1 8 4l-3 18 9-16c3-5 10-2 8 4-5 18-6 28-14 34-7 5-14 4-16-2Z" />
          <path d="M-72 60C-72 8-38-10-13-14h26c25 4 59 22 59 74Z" />
          <path d="M-12-36h24v30h-24z" />
          <ellipse cx="0" cy="-62" rx="32" ry="35" />
          <path d="M-33-64c-3-46 69-46 66 0l-8 14c-12-14-38-14-50 0Z" />
        </Lit>
        <circle className="tone2" cx="2" cy="-46" r="18" />
        <path className="lines" d="M-8-52c4-8 16-8 18 0M-6-42c4 6 12 6 14 0" />
        <path
          className="tone2"
          d="M-72 60C-72 8-38-10-13-14c22 26 50 44 84 58l1 16Z"
        />
        <path className="pin" d="M-22-34 26-58" />
        <circle className="gem" cx="29" cy="-59" r="5" />
      </g>
    </g>
  )
}

function Girl() {
  return (
    <g transform="translate(700 210)">
      <g className="who girl">
        <Lit>
          <path d="M62 24 100-34" className="limb thin" />
          <path d="M100-34 88-88" className="limb thin" />
          <path d="M-88 66C-86 10-48-10-15-16h30c33 6 71 26 73 82Z" />
          <path d="M-12-40h24v32h-24z" />
          <path d="M-33-70c-4-52 70-52 66 0 0 22-10 40-33 40s-33-18-33-40Z" />
          <path d="M-14-106c-8-18-22-26-36-22 6-14 24-16 36-6-2-14 4-24 16-28-4 10-3 18 1 25 8-14 24-18 38-10-14 1-24 12-27 41Z" />
          <rect
            x="60"
            y="-156"
            width="50"
            height="86"
            rx="7"
            transform="rotate(5 85 -113)"
          />
        </Lit>
        <g transform="rotate(5 85 -113)">
          <rect
            x="65"
            y="-150"
            width="40"
            height="74"
            rx="3"
            className="display"
          />
          <path d="M70-118h22" className="lit-line" />
          <path d="M92-118h8M74-108h22" className="pale-line" />
        </g>
        <path
          className="tone2"
          d="M-26-112c14-10 38-10 52 0l-5 26c-12 8-30 8-42 0Z"
        />
        <path
          className="teeth"
          d="M-18-88v14M-8-85v16M2-84v17M12-85v16M21-89v14"
        />
        <path
          className="strand"
          d="M-14-34c-4 12-12 16-10 28M18-36c2 10 10 14 8 26"
        />
      </g>
    </g>
  )
}

function Kid() {
  return (
    <g transform="translate(914 216)">
      <g className="who kid">
        <Lit>
          <path d="M-30-86-66-124" className="limb slim" />
          <path d="M-66-124-58-172" className="limb slim" />
          <circle cx="-57" cy="-180" r="14" />
          <path d="M30-86 70-112" className="limb slim" />
          <path d="M70-112 84-164" className="limb slim" />
          <circle cx="86" cy="-172" r="14" />
          <path d="M-20-104-44-88-38 60h76l6-148-24-16Z" />
          <path d="M-9-118H9v18H-9z" />
          <path d="M-29-138c-4-20 6-34 24-37-2-8 4-14 10-15-3 6 0 10 5 14 14 4 23 18 19 38-2 16-13 27-29 27s-27-11-29-27Z" />
        </Lit>
        <path
          className="tone2"
          d="M-20-104-44-88-38 60h76l6-148-24-16c-8 10-32 10-40 0Z"
        />
        <path className="lines" d="M-41-52h82M-40-34h80M-39-16h78" />
      </g>
    </g>
  )
}

function Cat() {
  return (
    <g transform="translate(1052 178)">
      <path className="tail" d="M18 40c34 2 20 46 34 66 8 12 20 8 22-2" />
      <Lit up={4}>
        <path d="M-32 44c-6-30 6-52 32-54 26 2 38 24 32 54Z" />
        <path
          className="ears"
          d="M-20-8c-2-10-2-20 0-30l14 10h12l14-10c2 10 2 20 0 30-4 12-36 12-40 0Z"
        />
      </Lit>
    </g>
  )
}

function Fan() {
  return (
    <g transform="translate(58 196)">
      <Lit up={4}>
        <path d="M-5 50H5V800H-5Z" />
        <circle r="54" />
      </Lit>
      <g className="tone2">
        <circle r="46" />
      </g>
      <g className="blades">
        {[0, 120, 240].map((a) => (
          <path
            key={a}
            transform={`rotate(${a})`}
            d="M0 0C-8-16-20-26-14-40-2-46 14-38 12-22 10-12 4-6 0 0Z"
          />
        ))}
      </g>
      <path className="grill" d="M0-46V46M-46 0H46M-33-33 33 33M33-33-33 33" />
      <circle r="30" className="grill" />
      <circle r="9" className="tone0" />
    </g>
  )
}

function Mac() {
  return (
    <g transform="translate(1112 150)">
      <path className="cable" d="M-14 60c-40 26-60-6-96 6" />
      <path d="M-4-10h92v64H-4z" className="tone2" />
      <path d="M1-5h82v54H1z" className="display" />
      <path d="M18 18h30" className="lit-line" />
      <path d="M48 18h18M26 31h32" className="pale-line" />
      <path d="M-18 54h120l6 8H-24Z" className="edge" />
      <path d="M-40 62h164V800h-164Z" className="tone0" />
    </g>
  )
}

export function People() {
  return (
    <svg
      className="people"
      viewBox="0 0 1480 420"
      preserveAspectRatio="xMidYMax meet"
    >
      <g className="around">
        <Mac />
        <Fan />
        <Uncle />
        <Aunt />
      </g>
      <Kid />
      <Grandma />
      <Girl />
      <g>
        <Lit up={4}>
          <path d="M352 268c0-30 14-46 44-47 200-6 420 5 650-1 34 0 48 18 47 48l4 800H346Z" />
          <path d="M300 306c-1-26 14-37 34-37s35 12 34 37l3 760h-74ZM1072 306c0-26 15-37 35-36 20 0 34 11 33 36l4 760h-70Z" />
        </Lit>
        <path
          className="seam"
          d="M722 226c3 40-4 90 2 200M356 300c10 4 14 6 24 4"
        />
      </g>
      <Cat />
    </svg>
  )
}
