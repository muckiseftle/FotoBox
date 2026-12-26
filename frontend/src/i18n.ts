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
    photoCodeTitle: 'Foto aufs Handy',
    photoCodeHint: 'Handy-Kamera auf den Code halten – dein Foto öffnet sich.',
    photoCodeAlt: 'QR-Code zum Foto',
    showWifiCode: 'Zurück zum WLAN-Code',
    nextPhotoCode: 'Verbunden? Weiter zum Foto-Code',
    wifi3Manual: 'Dann „Weiter zum Foto-Code“ tippen',
    shareOffline: 'Download per QR-Code gerade nicht möglich',
    shareOfflineHint: 'Die Fotobox ist in keinem Netzwerk. Admin → Netzwerk: WLAN verbinden oder Gäste-WLAN einschalten.',
    backIn: 'Zurück zur Kamera in {n} s',
    savePhoto: 'Foto speichern',
    wifiTitle: 'Foto aufs Handy',
    wifi1: 'Handy-Kamera auf den Code halten',
    wifi2: '„Verbinden“ tippen',
    wifi3: 'Dein Foto öffnet sich von selbst',
    waitingPhone: 'Warte auf dein Handy …',
    paired: 'Handy verbunden – dein Foto ist da!',
    notOpened: 'Nichts geöffnet? Diesen Code scannen.',
    alreadyIn: 'Schon im Fotobox-WLAN?',
    airdrop: 'AirDrop',
    airdropTitle: 'Per AirDrop aufs iPhone',
    airdrop1: 'Am iPhone: Einstellungen → Allgemein → AirDrop → „Für alle (10 Minuten)“.',
    airdrop2: 'Hier dein iPhone antippen.',
    airdrop3: 'Am iPhone „Annehmen“ tippen – fertig.',
    airdropDevices: 'Geräte in der Nähe',
    airdropSearching: 'Suche iPhones in der Nähe …',
    airdropTip: 'Dein iPhone taucht nicht auf? Dort kurz irgendein Foto über Teilen → AirDrop öffnen, dann erscheint es hier.',
    airdropContactsOnly: 'Ein iPhone ist da, nimmt aber nur von Kontakten an. Bitte AirDrop auf „Für alle (10 Minuten)“ stellen.',
    airdropAsking: 'Bitte auf „{name}“ „Annehmen“ tippen …',
    airdropSending: 'Wird gesendet … {p} %',
    airdropSent: 'Gesendet! Das Foto ist jetzt in deinen Fotos.',
    airdropDeclined: 'Am iPhone abgelehnt.',
    airdropFailed: 'Hat nicht geklappt – bitte nochmal antippen.',
    airdropCancelled: 'Abgebrochen.',
    airdropCancel: 'Abbrechen',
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
    photoCodeTitle: 'Photo to your phone',
    photoCodeHint: 'Point your phone camera at the code – your photo opens.',
    photoCodeAlt: 'QR code for the photo',
    showWifiCode: 'Back to the WiFi code',
    nextPhotoCode: 'Connected? Show the photo code',
    wifi3Manual: 'Then tap “Show the photo code”',
    shareOffline: 'Download by QR code is not available right now',
    shareOfflineHint: 'The booth is not on any network. Admin → Network: join a WiFi or turn on the guest WiFi.',
    backIn: 'Back to the camera in {n} s',
    savePhoto: 'Save photo',
    wifiTitle: 'Photo to your phone',
    wifi1: 'Point your phone camera at the code',
    wifi2: 'Tap “Join”',
    wifi3: 'Your photo opens by itself',
    waitingPhone: 'Waiting for your phone …',
    paired: 'Phone connected – your photo is there!',
    notOpened: 'Nothing opened? Scan this code.',
    alreadyIn: 'Already on the booth WiFi?',
    airdrop: 'AirDrop',
    airdropTitle: 'AirDrop to your iPhone',
    airdrop1: 'On your iPhone: Settings → General → AirDrop → “Everyone for 10 Minutes”.',
    airdrop2: 'Tap your iPhone here.',
    airdrop3: 'Tap “Accept” on your iPhone – done.',
    airdropDevices: 'Devices nearby',
    airdropSearching: 'Looking for iPhones nearby …',
    airdropTip: 'Your iPhone does not show up? Open any photo there via Share → AirDrop for a moment, then it appears here.',
    airdropContactsOnly: 'An iPhone is here but only accepts from contacts. Please set AirDrop to “Everyone for 10 Minutes”.',
    airdropAsking: 'Please tap “Accept” on “{name}” …',
    airdropSending: 'Sending … {p} %',
    airdropSent: 'Sent! The photo is now in your Photos.',
    airdropDeclined: 'Declined on the iPhone.',
    airdropFailed: 'That did not work – please tap again.',
    airdropCancelled: 'Cancelled.',
    airdropCancel: 'Cancel',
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
