interface DetectedBarcode {
  rawValue: string;
}

interface NativeDetector {
  detect(source: CanvasImageSource): Promise<DetectedBarcode[]>;
}

interface NativeDetectorClass {
  new (options?: { formats: string[] }): NativeDetector;
  getSupportedFormats?: () => Promise<string[]>;
}

export type FrameDecoder = (video: HTMLVideoElement) => Promise<string | null>;

const MAX_SIDE = 640;

async function nativeDetector(): Promise<NativeDetector | null> {
  const Detector = (globalThis as { BarcodeDetector?: NativeDetectorClass }).BarcodeDetector;
  if (!Detector) return null;
  try {
    const formats = (await Detector.getSupportedFormats?.()) ?? [];
    if (!formats.includes("qr_code")) return null;
    return new Detector({ formats: ["qr_code"] });
  } catch {
    return null;
  }
}

export async function createFrameDecoder(): Promise<FrameDecoder> {
  const [detector, { default: jsQR }] = await Promise.all([nativeDetector(), import("jsqr")]);
  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d", { willReadFrequently: true });
  let useNative = detector !== null;

  function decodeFrame(video: HTMLVideoElement): string | null {
    const width = video.videoWidth;
    const height = video.videoHeight;
    if (!context || width === 0 || height === 0) return null;
    const side = Math.min(width, height);
    const size = Math.min(side, MAX_SIDE);
    if (canvas.width !== size) {
      canvas.width = size;
      canvas.height = size;
    }
    context.drawImage(video, (width - side) / 2, (height - side) / 2, side, side, 0, 0, size, size);
    const image = context.getImageData(0, 0, size, size);
    return jsQR(image.data, size, size, { inversionAttempts: "attemptBoth" })?.data || null;
  }

  return async (video) => {
    if (useNative && detector) {
      try {
        const found = await detector.detect(video);
        return found.find((item) => item.rawValue)?.rawValue ?? null;
      } catch {
        useNative = false;
      }
    }
    return decodeFrame(video);
  };
}
