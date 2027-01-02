/**
 * The code of the recovery sheet, drawn and read in the page (BKP-2.3, BKP-5.1): the only file that
 * names the library that does both (`spec/decisions/0006-recovery-sheet-code.md`).
 */

import { encodeQR } from "qr";
import { decodeQR } from "qr/decode.js";

/** The longest side that is read, in pixels: a larger picture is slower and reads no better. */
const LONGEST = 1280;
/** The wait between two readings, in milliseconds. */
const BETWEEN = 100;
/** How many seconds a camera may give no new picture before its picture is asked for again, and before the page says that it has none. */
const ASKED_AGAIN = 2;
const WITHOUT_PICTURE = 8;
const PIXEL = 4;

/** Why there is no camera: the device has none that this page can use, or the person refused it. */
export type CameraFailure = "absent" | "refused";

/** The rows of a code, without its margin: `1` is dark. */
export function codeRows(text: string): readonly string[] {
  const rows = encodeQR(text, "raw", { ecc: "medium", border: 1 });
  return rows.slice(1, -1).map((row) => row.slice(1, -1).map((dark) => (dark ? "1" : "0")).join(""));
}

/** The text of the code in a picture; null when there is none that can be read. */
function read(picture: ImageData): string | null {
  if (picture.data.length !== picture.width * picture.height * PIXEL) return null;
  try {
    return decodeQR({ width: picture.width, height: picture.height, data: picture.data });
  } catch {
    return null;
  }
}

/** Shows `stream` in `video`. Nobody waits for `play`: a browser may never say that it began, also while the picture comes. */
function show(video: HTMLVideoElement, stream: MediaStream | null): void {
  video.srcObject = null;
  video.srcObject = stream;
  video.play().catch(() => undefined);
}

/** The camera of the device, only while the person asks for it. No picture leaves the page nor is kept. */
export class SheetCamera {
  private stream: MediaStream | null = null;
  private open = true;

  /**
   * `accept` is told each text that is read, and says whether it is the one: then the camera stops. A
   * code with any other text is ignored. `seconds` is the clock of the console.
   */
  constructor(
    private readonly accept: (text: string) => boolean,
    private readonly seconds: () => number,
  ) {}

  /**
   * Opens the camera, shows it in `video` and reads it until the one that is accepted comes: null then, and when the person stops
   * it; why not, when the camera cannot open or gives no picture. It never waits for one without an end.
   */
  async start(video: HTMLVideoElement): Promise<CameraFailure | null> {
    // Without a secure address the browser has no such member.
    const devices = navigator.mediaDevices as MediaDevices | undefined;
    if (devices === undefined) return "absent";
    try {
      this.stream = await devices.getUserMedia({ audio: false, video: { facingMode: "environment", width: { ideal: LONGEST } } });
      if (!this.open) this.stop();
    } catch (error) {
      this.stop();
      return error instanceof DOMException && error.name === "NotAllowedError" ? "refused" : "absent";
    }
    show(video, this.stream);
    return await this.look(video, document.createElement("canvas"));
  }

  /** Closes the camera: its light goes off. */
  stop(): void {
    this.open = false;
    for (const track of this.stream?.getTracks() ?? []) track.stop();
    this.stream = null;
  }

  private async look(video: HTMLVideoElement, canvas: HTMLCanvasElement): Promise<CameraFailure | null> {
    let [at, since, isAskedAgain] = [-1, this.seconds(), false];
    while (this.open) {
      const waited = this.seconds() - since;
      if (video.currentTime !== at && video.videoWidth > 0) {
        [at, since, isAskedAgain] = [video.currentTime, this.seconds(), false];
        const text = this.picture(video, canvas);
        if (text !== null && this.accept(text)) this.stop();
      } else if (waited > WITHOUT_PICTURE) {
        this.stop();
        return "absent";
      } else if (waited > ASKED_AGAIN && !isAskedAgain) {
        isAskedAgain = true;
        show(video, this.stream);
      }
      await new Promise((resolve) => setTimeout(resolve, BETWEEN));
    }
    return null;
  }

  private picture(video: HTMLVideoElement, canvas: HTMLCanvasElement): string | null {
    const { videoWidth, videoHeight } = video;
    const context = canvas.getContext("2d", { willReadFrequently: true });
    if (context === null || videoWidth === 0 || videoHeight === 0) return null;
    const scale = Math.min(1, LONGEST / Math.max(videoWidth, videoHeight));
    canvas.width = Math.round(videoWidth * scale);
    canvas.height = Math.round(videoHeight * scale);
    context.drawImage(video, 0, 0, canvas.width, canvas.height);
    return read(context.getImageData(0, 0, canvas.width, canvas.height));
  }
}
