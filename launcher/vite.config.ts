import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// https://vitejs.dev/config/
export default defineConfig({
  plugins: [react()],

  // Tauri требует явного указания порта
  clearScreen: false,

  // Tauri использует переменную окружения для определения dev сервера
  envPrefix: ['VITE_', 'TAURI_'],

  build: {
    // Tauri использует Chromium на Windows и WebKit на macOS и Linux
    target: process.env.TAURI_PLATFORM == 'windows' ? 'chrome105' : 'safari13',
    // Минификация для production
    minify: !process.env.TAURI_DEBUG ? 'esbuild' : false,
    // Генерировать source maps для отладки
    sourcemap: !!process.env.TAURI_DEBUG,
  },

  server: {
    port: 1420,
    strictPort: true,
    watch: {
      // Tauri игнорирует изменения в src-tauri
      ignored: ['**/src-tauri/**'],
    },
  },
});

