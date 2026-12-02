import { useState } from 'react'
import { Field, Options, Result } from './Fields'
import { codec } from './text'
export default function Codec() {
  const [text, setText] = useState(''),
    [mode, setMode] = useState('Encode')
  return (
    <div className="workgrid">
      <section>
        <Options
          label="Direction"
          value={mode}
          options={['Encode', 'Decode']}
          change={setMode}
        />
        <Field label={mode === 'Encode' ? 'UTF-8 text' : 'Base64 input'}>
          <textarea
            maxLength={65536}
            value={text}
            onChange={(e) => setText(e.target.value)}
          />
        </Field>
      </section>
      <Result
        key={mode + text}
        compute={() => codec(text, mode === 'Encode')}
      />
    </div>
  )
}
