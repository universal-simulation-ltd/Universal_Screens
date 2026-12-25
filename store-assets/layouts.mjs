// Universal Screens' own store pictures: the app icon's idea, drawn large.
// A desk screen and a phone on teal share ONE orange disc, so each picture
// shows what the computer shows (scenes/, invented) and the real phone app
// running it. Drawn in units of the stage height / 932. `side` is where the
// phone stands; the chips take the other side.
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;')
const monitor = (scene, x, y, w, px) => {
  const h = w * 0.625, b = w * 0.016
  return `<div class="us-stand" style="left:${px(x + w * 0.42)};top:${px(y + h)};width:${px(w * 0.16)};height:${px(w * 0.12)}"></div>
  <div class="us-foot" style="left:${px(x + w * 0.3)};top:${px(y + h + w * 0.11)};width:${px(w * 0.4)};height:${px(w * 0.022)}"></div>
  <div class="us-mon" style="left:${px(x)};top:${px(y)};width:${px(w)};height:${px(h)};padding:${px(b)};border-radius:${px(w * 0.03)}"><img src="/app/scenes/${scene}.png" alt="" style="border-radius:${px(w * 0.016)}"></div>`
}
function disc(ctx, t, [cap]) {
  const [SW, SH] = ctx.cls.stage, u = SH / 932, W = SW / u, o = ctx.screen ?? {}
  const px = (n) => `${Math.round(n * u)}px`, right = o.side !== 'left'
  const top = o.hero ? 92 : 58, mw = W - 44, my = top + 172, devW = W > 480 ? 262 : 246
  const mh = mw * 0.625, devX = right ? W - devW - 26 : 26, devY = Math.min(my + mh - 46, 932 - devW * cap.aspect - 22)
  const cx = right ? 26 : devW + 44
  return `<div class="canvas us" style="--fit:${ctx.fit};--u:${u}px"><div class="stage clip" style="--stage-w:${SW}px;--stage-h:${SH}px">
    <div class="us-disc" style="left:${px((right ? W * 0.62 : W * 0.38) - 330)};top:${px(520)};width:${px(660)};height:${px(660)}"></div>
    ${o.hero ? `<div class="us-lock" style="left:${px(28)};top:${px(36)}"><img src="/icon.png" alt=""><span>${esc(ctx.app)}</span></div>` : ''}
    <h1 class="us-head" data-fit style="left:${px(28)};top:${px(top)};width:${px(W - 56)}">${t.headline.map((l) => `<span class="l">${esc(l)}</span>`).join('')}</h1>
    <div class="us-cap" data-fit style="left:${px(30)};top:${px(top + 118)};width:${px(W - 60)}">${esc(t.caption)}</div>
    ${monitor(o.scene, 22, my, mw, px)}
    ${ctx.kit.device(ctx, cap, { w: Math.round(devW * u), left: Math.round(devX * u), top: Math.round(devY * u), rot: 0, z: 3 })}
    <div class="us-chips" style="left:${px(cx)};top:${px(my + mh + 92)};width:${px(W - devW - 70)}">${t.chips.map((c) => `<span>${esc(c)}</span>`).join('')}</div>
  </div></div>`
}
/** The second screen: the phone on its side under the computer, as a display of
 *  its own. Its capture is stored upright, so the kit's real frame still fits. */
function beside(ctx, t, [cap]) {
  const [SW, SH] = ctx.cls.stage, u = SH / 932, W = SW / u, px = (n) => `${Math.round(n * u)}px`
  const mw = W - 44, my = 230, long = W - 36, devW = long / cap.aspect, cy = my + mw * 0.625 + 92 + devW / 2
  return `<div class="canvas us" style="--fit:${ctx.fit};--u:${u}px"><div class="stage clip" style="--stage-w:${SW}px;--stage-h:${SH}px">
    <div class="us-disc" style="left:${px(W * 0.5 - 330)};top:${px(520)};width:${px(660)};height:${px(660)}"></div>
    <h1 class="us-head" data-fit style="left:${px(28)};top:${px(58)};width:${px(W - 56)}">${t.headline.map((l) => `<span class="l">${esc(l)}</span>`).join('')}</h1>
    <div class="us-cap" data-fit style="left:${px(30)};top:${px(176)};width:${px(W - 60)}">${esc(t.caption)}</div>
    ${monitor(ctx.screen.scene, 22, my, mw, px)}
    ${ctx.kit.device(ctx, cap, { w: Math.round(devW * u), left: Math.round((W - devW) / 2 * u), top: Math.round((cy - long / 2) * u), rot: -90, z: 3 })}
    <div class="us-chips row" style="left:${px(26)};top:${px(cy + devW / 2 + 28)};width:${px(W - 52)}">${t.chips.map((c) => `<span>${esc(c)}</span>`).join('')}</div>
  </div></div>`
}
function graphic(app, t, { caps: [cap] }) {
  const px = (n) => `${n}px`, h = 404, w = Math.round(h / cap.aspect)
  return `<div class="us us-fg"><div class="us-disc" style="left:560px;top:90px;width:620px;height:620px"></div>
    <div class="us-lock" style="--u:1.85px;left:44px;top:52px"><img src="/icon.png" alt=""><span>${esc(app)}</span></div>
    <h1 class="us-head" style="--u:1.02px;left:46px;top:178px">${t.tagline.map((l) => `<span class="l">${esc(l)}</span>`).join('')}</h1>
    <div class="us-cap" style="--u:1.2px;left:48px;top:318px">${t.sub.map(esc).join('<br>')}</div>
    ${monitor('film', 500, 70, 430, px)}
    <div class="us-ph" style="left:${900 - w / 2 + 10}px;top:64px;width:${w}px;height:${h}px"><img src="${cap.src}" alt=""></div></div>`
}
export const LAYOUTS = { disc, beside }
export const FEATURE_GRAPHICS = { disc: graphic }
