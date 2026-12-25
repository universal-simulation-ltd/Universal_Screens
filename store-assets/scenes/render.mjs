// Renders the invented desktop scenes and slides to scenes/<id>.png (1920x1200;
// `side`, the second screen a phone asks for, 1920x1080),
// .jpg for the clicker's previews and .h264 for the stand-in computer's stream.
import path from 'node:path'; import { execFileSync } from 'node:child_process'; import { fileURLToPath, pathToFileURL } from 'node:url'
const dir = path.dirname(fileURLToPath(import.meta.url))
const { chromium } = await import(pathToFileURL(process.env.PLAYWRIGHT ?? path.resolve(dir, '../../../../backoffice/universal-platform/node_modules/playwright/index.mjs')).href)
const b = await chromium.launch(); const p = await b.newPage({ viewport: { width: 1920, height: 1200 } })
await p.goto(pathToFileURL(path.join(dir, 'scenes.html')).href)
for (const id of ['film', 'doc', 'side', 'home', 'slide1', 'slide2', 'slide3']) {
  await p.evaluate((i) => { document.querySelectorAll('.d').forEach((d) => { d.style.display = d.id === i ? 'block' : 'none' }); return document.fonts.ready }, id)
  const f = path.join(dir, id); await p.screenshot({ path: f + '.png', clip: { x: 0, y: 0, width: 1920, height: id === 'side' ? 1080 : 1200 } })
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', f + '.png', '-q:v', '2', f + '.jpg'])
  if (!id.startsWith('slide')) execFileSync('ffmpeg', ['-v', 'error', '-y', '-i', f + '.png', '-frames:v', '1', '-c:v', 'libx264', '-crf', '8', '-pix_fmt', 'yuv420p', '-color_range', 'tv', '-colorspace', 'bt709', '-vf', 'scale=out_color_matrix=bt709:out_range=tv', '-bsf:v', 'h264_mp4toannexb', '-f', 'h264', f + '.h264'])
}
await b.close()
