import { useState } from 'react'
import { Field } from './Fields'
import { statistics } from './text'
export default function Words() {
  const [text, setText] = useState('')
  return (
    <div className="workgrid">
      <Field label="Source text">
        <textarea
          placeholder="Type or paste a passage…"
          maxLength={65536}
          value={text}
          onChange={(e) => setText(e.target.value)}
        />
      </Field>
      <section className="output">
        <h3>Text statistics</h3>
        {Object.entries(statistics(text)).map(([label, value]) => (
          <div className="kv" key={label}>
            <span>{label}</span>
            <b>{value.toLocaleString()}</b>
          </div>
        ))}
      </section>
    </div>
  )
}
