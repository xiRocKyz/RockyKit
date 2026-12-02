import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import metadata from './package.json'

export default defineConfig({
  plugins: [react(), {
    name: 'product-title',
    transformIndexHtml: html => html.replace('%PRODUCT_NAME%', metadata.displayName),
  }],
  clearScreen: false,
  server: { watch: { ignored: ['**/src-tauri/**'] } },
})
