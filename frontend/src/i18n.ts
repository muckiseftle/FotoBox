import { api } from './api';

export type Lang = 'de' | 'en';

const dict: Record<Lang, Record<string, string>> = {
  de: {
    gallery: 'Galerie',
    admin: 'Admin',
    home: 'Start',
    shutter: 'Foto auslösen',
    retake: 'Nochmal',
    toGallery: 'Zur Galerie',
    print: 'Drucken',
    printSending: 'Sende an Drucker …',
    printing: 'Wird gedruckt …',
    printed: 'Gedruckt',
    printError: 'Druckfehler',
    scanHint: 'Scan zum Herunterladen aufs Handy',
    wifiStep: 'WLAN verbinden',
    wifiHintManual: 'Mit der Handy-Kamera scannen und „Verbinden“ tippen.',
    photoStep: 'Foto öffnen',
    photoHint: 'Danach diesen Code scannen.',
    wifiTitle: 'Foto aufs Handy',
    wifi1: 'Handy-Kamera auf den Code halten',
    wifi2: '„Verbinden“ tippen',
    wifi3: 'Dein Foto öffnet sich von selbst',
    waitingPhone: 'Warte auf dein Handy …',
    paired: 'Handy verbunden – dein Foto ist da!',
    pairedMany: '{n} Handys verbunden – das Foto ist da!',
    notOpened: 'Nichts geöffnet? Diesen Code scannen.',
    alreadyIn: 'Schon im Fotobox-WLAN?',
    captureFailed: 'Aufnahme fehlgeschlagen',
    unknownError: 'Unbekannter Fehler',
    photos: 'Fotos',
    noPhotos: 'Noch keine Fotos.',
    download: 'Herunterladen',
    delete: 'Löschen',
    confirmDelete: 'Dieses Foto löschen?',
    smile: 'Lächeln!',
    composing: 'Collage wird erstellt …',
    shot: 'Bild',
    close: 'Schließen',
    noPhotosText: 'Sobald das erste Foto aufgenommen ist, erscheint es hier.',
    takeFirst: 'Erstes Foto machen',
    loadError: 'Konnte nicht geladen werden',
    loadErrorText: 'Die Verbindung zur SnapStation ist unterbrochen. Bitte erneut versuchen.',
    retry: 'Erneut versuchen',
    language: 'Sprache wechseln',
  },
  en: {
    gallery: 'Gallery',
    admin: 'Admin',
    home: 'Home',
    shutter: 'Take photo',
    retake: 'Retake',
    toGallery: 'To gallery',
    print: 'Print',
    printSending: 'Sending to printer …',
    printing: 'Printing …',
    printed: 'Printed',
    printError: 'Print error',
    scanHint: 'Scan to download to your phone',
    wifiStep: 'Join WiFi',
    wifiHintManual: 'Scan with your phone camera and tap “Join”.',
    photoStep: 'Open photo',
    photoHint: 'Then scan this code.',
    wifiTitle: 'Photo to your phone',
    wifi1: 'Point your phone camera at the code',
    wifi2: 'Tap “Join”',
    wifi3: 'Your photo opens by itself',
    waitingPhone: 'Waiting for your phone …',
    paired: 'Phone connected – your photo is there!',
    pairedMany: '{n} phones connected – the photo is there!',
    notOpened: 'Nothing opened? Scan this code.',
    alreadyIn: 'Already on the booth WiFi?',
    captureFailed: 'Capture failed',
    unknownError: 'Unknown error',
    photos: 'photos',
    noPhotos: 'No photos yet.',
    download: 'Download',
    delete: 'Delete',
    confirmDelete: 'Delete this photo?',
    smile: 'Smile!',
    composing: 'Creating collage …',
    shot: 'Shot',
    close: 'Close',
    noPhotosText: 'As soon as the first photo is taken, it shows up here.',
    takeFirst: 'Take the first photo',
    loadError: "Couldn't load",
    loadErrorText: 'The connection to SnapStation was interrupted. Please try again.',
    retry: 'Try again',
    language: 'Switch language',
  },
};

let lang: Lang = 'de';

export function getLang(): Lang {
  return lang;
}

export function setLang(l: Lang): void {
  lang = l;
  try {
    localStorage.setItem('lang', l);
  } catch {
    /* private mode */
  }
}

export function t(key: string): string {
  return dict[lang][key] ?? dict.de[key] ?? key;
}

/** Resolve the initial language: local override, else the server default. */
export async function initLang(): Promise<void> {
  const stored = localStorage.getItem('lang');
  if (stored === 'de' || stored === 'en') {
    lang = stored;
    return;
  }
  try {
    const c = await api.getComfort();
    lang = c.language === 'en' ? 'en' : 'de';
  } catch {
    /* keep default */
  }
}
