import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  // Fontes como arquivo: a política de segurança da janela não aceita fonte embutida
  build: { target: 'safari16', assetsInlineLimit: 0 },
  server: { port: 1430, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } }
})
