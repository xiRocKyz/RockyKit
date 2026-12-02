import { indexOf, type Tool } from '../registry'

// An oblique projection keeps dials, paper edges and engraved rules in one plane.
export function Instrument({ tool }: { tool: Tool }) {
  const display: Record<string, [string, string]> = {
    contrast: ['Aa', 'sRGB'],
    json: ['{ }', 'JSON'],
    words: ['Ab', 'TEXT'],
    base: ['01', 'BASE'],
    type: ['Rr', 'TYPE'],
    codec: ['64', 'UTF-8'],
  }
  const [glyph, label] = display[tool.id]
  return (
    <svg className="instrument" viewBox="0 0 400 220" aria-hidden="true">
      <defs>
        <pattern
          id="microgrid"
          width="15"
          height="15"
          patternUnits="userSpaceOnUse"
        >
          <circle cx="1" cy="1" r=".8" fill="#777d6b" opacity=".43" />
        </pattern>
        <pattern id="hatch" width="4" height="4" patternUnits="userSpaceOnUse">
          <path d="m0 4 4-4" stroke="#53584c" strokeWidth=".6" />
        </pattern>
      </defs>
      <rect width="400" height="220" fill="url(#microgrid)" />
      <g fill="none" stroke="#808772" strokeWidth=".8">
        <path strokeDasharray="3 5" d="m30 177 265-133 M138 205 215-108" />
        <path d="M16 18h10m-5-5v10m354 178h10m-5-5v10" />
      </g>
      <g
        transform="translate(72 94) matrix(1 -.40 .75 .56 0 0)"
        stroke="#30352c"
        strokeLinejoin="round"
      >
        <path
          d="M0 0h190v128H0z"
          transform="translate(-8 14)"
          fill="#909580"
          opacity=".35"
          stroke="none"
        />
        <path d="m0 118 190 0 -8 15H-8z" fill="#727969" />
        <path d="M190 0v118l-8 15V15z" fill="#505649" />
        <rect width="190" height="118" rx="4" fill="#c2c6ad" />
        <rect x="6" y="6" width="178" height="106" rx="2" fill="#e6e6d7" />
        <rect x="16" y="16" width="103" height="67" rx="2" fill="#292f27" />
        <path d="M67 17h51v65H67z" fill="#f0efdc" stroke="none" />
        <text
          x="22"
          y="64"
          fontFamily="Georgia,serif"
          fontSize="44"
          fill="#ebe9d5"
          stroke="none"
        >
          {glyph[0]}
        </text>
        <text
          x="75"
          y="64"
          fontFamily="Georgia,serif"
          fontSize="44"
          fill="#33392f"
          stroke="none"
        >
          {glyph[1]}
        </text>
        <rect x="130" y="15" width="44" height="67" rx="2" fill="#b65134" />
        {Array.from({ length: 7 }, (_, i) => (
          <path key={i} d={'M138 ' + (21 + i * 4) + 'h28'} stroke="#773824" />
        ))}
        <circle cx="152" cy="63" r="10" fill="#e8ddbd" />
        <path d="m152 63 5-6" strokeWidth="2.5" />
        {Array.from({ length: 22 }, (_, i) => (
          <path
            key={i}
            d={'M' + (16 + i * 4.8) + ' 89v' + (i % 5 === 0 ? 10 : 5)}
            strokeWidth=".8"
          />
        ))}
        <text
          x="131"
          y="100"
          fontSize="9"
          stroke="none"
          fill="#3f4639"
          fontFamily="monospace"
        >
          {label}
        </text>
        {[
          [9, 9],
          [181, 9],
          [9, 109],
          [181, 109],
        ].map(([x, y]) => (
          <circle key={x + ':' + y} cx={x} cy={y} r="1.3" fill="#525747" />
        ))}
      </g>
      <g stroke="#676d5c" strokeWidth=".8" fill="none">
        <path d="m126 148-33 25H50m234-110 30-25h37" />
        <circle cx="126" cy="148" r="2" />
        <circle cx="284" cy="63" r="2" />
      </g>
      <g fontFamily="monospace" fontSize="8.5" fill="#444b3d">
        <text x="49" y="187">
          FIG. {indexOf(tool)}
        </text>
        <text x="318" y="32">
          {label}
        </text>
      </g>
    </svg>
  )
}
