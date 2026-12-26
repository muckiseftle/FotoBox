//! Shared look of the small server-rendered pages guests open on their phones
//! (photo page, guest-WiFi portal, event library). They must appear at once on
//! a phone that has just joined the WiFi, so they do not load the app – only
//! this style sheet, in the colours of the event.

use crate::branding::{rgb, Theme};

/// Relative luminance (WCAG) of a `#rrggbb` colour.
fn luminance(hex: &str) -> f64 {
    let c = rgb(hex).map(|v| {
        let c = f64::from(v) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Readable text colour (near-black or white) on top of a hex colour.
pub(crate) fn on_color(hex: &str) -> &'static str {
    let l = luminance(hex);
    // Contrast against near-black (#17131f, luminance ≈ 0.007) vs. white.
    if (l + 0.05) / 0.057 >= 1.05 / (l + 0.05) {
        "#17131f"
    } else {
        "#ffffff"
    }
}

/// `<head>` content after the title: theme colours and the page style.
pub(crate) fn head(theme: &Theme) -> String {
    let brand = &theme.primary;
    let bg = &theme.background;
    let on_brand = on_color(brand);
    // Text and surfaces follow the brightness of the chosen background.
    let (scheme, ink, mix) = if on_color(bg) == "#ffffff" {
        ("dark", "#f4f1f8", "#ffffff")
    } else {
        ("light", "#17131f", "#17131f")
    };
    format!(
        r#"<meta charset="utf-8"/>
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover"/>
<meta name="color-scheme" content="{scheme}"/><meta name="theme-color" content="{bg}"/>
<style>
  @font-face{{font-family:Bricolage;src:url(/fonts/bricolage.woff2) format("woff2");font-weight:200 800;font-display:swap}}
  @font-face{{font-family:Instrument;src:url(/fonts/instrument.woff2) format("woff2");font-weight:400 700;font-display:swap}}
  :root{{color-scheme:{scheme};--brand:{brand};--on-brand:{on_brand};--bg:{bg};--ink:{ink};
    --soft:color-mix(in srgb,var(--ink) 74%,var(--bg));--panel:color-mix(in srgb,{mix} 10%,var(--bg))}}
  *{{box-sizing:border-box}}
  body{{margin:0;background:var(--bg);color:var(--ink);font:16px/1.5 Instrument,system-ui,sans-serif;text-align:center;
    -webkit-tap-highlight-color:transparent;-webkit-text-size-adjust:100%}}
  .wrap{{max-width:560px;margin:0 auto;padding:max(20px,env(safe-area-inset-top)) max(16px,env(safe-area-inset-right))
    max(96px,env(safe-area-inset-bottom)) max(16px,env(safe-area-inset-left))}}
  .wrap.wide{{max-width:1100px}}
  h1{{font:700 1.75rem/1.15 Bricolage,system-ui,sans-serif;letter-spacing:-.02em;margin:4px 0 6px;text-wrap:balance;overflow-wrap:anywhere}}
  h2{{font:600 1.0625rem/1.3 Bricolage,system-ui,sans-serif;margin:36px 0 12px}}
  .sub{{margin:0 0 20px;color:var(--soft);text-wrap:balance}}
  .kicker{{margin:0 0 10px;font-weight:600;color:var(--soft)}}
  img.photo{{display:block;width:100%;border-radius:6px;-webkit-touch-callout:default;user-select:auto}}
  .actions{{display:flex;gap:10px;justify-content:center;flex-wrap:wrap;margin-top:16px}}
  .btn{{display:inline-flex;align-items:center;justify-content:center;min-height:52px;padding:12px 24px;border:0;
    border-radius:14px;background:var(--brand);color:var(--on-brand);font:600 1.0625rem Instrument,system-ui,sans-serif;
    text-decoration:none;cursor:pointer;transition:scale .15s ease-out;-webkit-user-select:none;user-select:none}}
  .btn:active{{scale:.96}}
  .btn.ghost{{background:var(--panel);color:var(--ink);font-weight:500}}
  .btn[disabled]{{opacity:.55}}
  .btn:focus-visible,a:focus-visible,input:focus-visible{{outline:3px solid var(--brand);outline-offset:3px}}
  .hint{{color:var(--soft);font-size:.9375rem;margin:14px auto 0;max-width:36ch;text-wrap:pretty}}
  .grid{{display:grid;grid-template-columns:repeat(auto-fill,minmax(104px,1fr));gap:4px}}
  .grid>*{{position:relative;display:block;aspect-ratio:1;border-radius:4px;overflow:hidden;background:var(--panel)}}
  .grid img{{width:100%;height:100%;object-fit:cover;display:block}}
  .empty{{padding:48px 8px;color:var(--soft)}}
  .bar{{position:fixed;left:12px;right:12px;bottom:max(12px,env(safe-area-inset-bottom));max-width:536px;margin:0 auto;
    display:none;align-items:center;gap:12px;padding:10px 10px 10px 18px;border-radius:18px;background:var(--panel);
    box-shadow:0 12px 40px rgb(0 0 0/.45);text-align:left;animation:up .25s cubic-bezier(.23,1,.32,1)}}
  .bar p{{flex:1;margin:0;font-weight:600}}
  @keyframes up{{from{{translate:0 16px;opacity:0}}}}
  input[type=email]{{width:100%;min-height:52px;margin-top:14px;padding:12px 16px;border-radius:14px;
    border:1px solid color-mix(in srgb,var(--ink) 45%,var(--bg));background:transparent;color:var(--ink);font:inherit}}
  .note{{margin-top:36px;color:var(--soft);font-size:.875rem;text-wrap:pretty}}
  @media (prefers-reduced-motion:reduce){{.btn{{transition:none}}.bar{{animation:none}}}}
</style>"#
    )
}

/// Script that saves the photo of `#save` (attribute `data-token`) straight
/// into the phone's photo library where possible.
///
/// iOS only opens the share sheet ("Save Image") when `share()` runs in the tap
/// itself, so the photo is loaded right away: the page shows the small preview
/// at once, the full photo follows (one download for picture and saving).
pub(crate) const SAVE_SCRIPT: &str = r#"(function(){
  var save=document.getElementById('save');
  if(!save)return;
  var tok=save.getAttribute('data-token'),file=null;
  fetch('/p/'+tok).then(function(r){return r.blob();}).then(function(b){
    file=new File([b],'snapstation-'+tok.slice(0,8)+'.jpg',{type:b.type||'image/jpeg'});
    var hero=document.getElementById('hero');
    if(hero)hero.src=URL.createObjectURL(b);
  }).catch(function(){});
  save.addEventListener('click',function(){
    if(file&&navigator.canShare&&navigator.canShare({files:[file]})){
      navigator.share({files:[file]}).catch(function(e){
        if(!e||e.name!=='AbortError')location.href='/portal/download/'+tok;
      });
      return;
    }
    location.href='/portal/download/'+tok;
  });
})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_colour() {
        assert_eq!(on_color("#ffd447"), "#17131f");
        assert_eq!(on_color("#1e3a8a"), "#ffffff");
        assert_eq!(on_color("#17131f"), "#ffffff");
        assert_eq!(on_color("#ffffff"), "#17131f");
    }
}
