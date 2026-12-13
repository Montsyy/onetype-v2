export type AppErrorKind =
  | "permission"
  | "notFound"
  | "exists"
  | "invalid"
  | "io"
  | "internal"
  | "transfer"
  | "cancelled"
  | "unknown";

export interface AppError {
  kind: AppErrorKind;
  message: string;
}

export class UserError extends Error {
  constructor(
    message: string,
    readonly kind: AppErrorKind = "invalid",
  ) {
    super(message);
  }
}

function classify(raw: string): AppError {
  const text = raw.toLowerCase();
  if (text.includes("forbidden path") || text.includes("not allowed")) {
    return { kind: "permission", message: "Akses ke lokasi ini belum diizinkan. Pilih ulang folder penyimpanan." };
  }
  if (text.includes("os error 13") || text.includes("permission denied") || text.includes("os error 5")) {
    return { kind: "permission", message: "Izin akses ditolak oleh sistem." };
  }
  if (text.includes("os error 2") || text.includes("os error 3") || text.includes("not found")) {
    return { kind: "notFound", message: "File atau folder tidak ditemukan." };
  }
  if (text.includes("os error 17") || text.includes("os error 80") || text.includes("already exists")) {
    return { kind: "exists", message: "File dengan nama itu sudah ada." };
  }
  if (text.includes("os error 28") || text.includes("os error 112") || text.includes("no space")) {
    return { kind: "io", message: "Ruang penyimpanan penuh." };
  }
  return { kind: "unknown", message: raw };
}

export function toAppError(error: unknown): AppError {
  if (error instanceof UserError) return { kind: error.kind, message: error.message };
  if (typeof error === "string") return classify(error);
  if (error && typeof error === "object") {
    const candidate = error as Partial<AppError>;
    if (typeof candidate.message === "string") {
      const classified = classify(candidate.message);
      if (candidate.kind && candidate.kind !== "io") {
        return { kind: candidate.kind, message: classified.kind === "unknown" ? candidate.message : classified.message };
      }
      return classified;
    }
  }
  return { kind: "unknown", message: String(error) };
}

export function errorMessage(error: unknown): string {
  return toAppError(error).message;
}
