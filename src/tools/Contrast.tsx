import { useState } from 'react'
import { ArrowLeftRight } from 'lucide-react'
import { contrastRatio } from './math'
import { Field } from './Fields'

export default function Contrast() {
  const [fg, setFg] = useState('#292d28'),
    [bg, setBg] = useState('#eeece4')
  const ratio = contrastRatio(fg, bg)
  const swatches = [
    { value: fg, set: setFg, label: 'Foreground' },
    { value: bg, set: setBg, label: 'Background' },
  ]
  return (
    <div className="workgrid">
      <section>
        <div className="typeproof" style={{ color: fg, backgroundColor: bg }}>
          <strong>Aa</strong>
          <span>The quick brown fox jumps over the lazy dog.</span>
        </div>
        <div className="swatches">
          {swatches.map(({ value, set, label }) => (
            <Field key={label} label={label}>
              <span className="swatch">
                <input
                  aria-label={label}
                  type="color"
                  value={value}
                  onChange={(e) => set(e.target.value)}
                />
                <code>{value.toUpperCase()}</code>
              </span>
            </Field>
          ))}
        </div>
        <button
          className="minor"
          onClick={() => {
            setFg(bg)
            setBg(fg)
          }}
        >
          <ArrowLeftRight /> Swap colours
        </button>
      </section>
      <section className="output">
        <h3>Contrast ratio</h3>
        <p className="bigvalue">
          {ratio.toFixed(2)}
          <small> : 1</small>
        </p>
        <div aria-live="polite">
          {[
            ['AA · normal text', 4.5],
            ['AA · large text', 3],
            ['AAA · normal text', 7],
            ['AAA · large text', 4.5],
          ].map(([label, threshold]) => (
            <div className="kv" key={label}>
              <span>{label}</span>
              <b>{ratio >= Number(threshold) ? 'Pass' : 'Fail'}</b>
            </div>
          ))}
        </div>
      </section>
    </div>
  )
}
