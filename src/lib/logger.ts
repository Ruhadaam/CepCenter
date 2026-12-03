import { debug, error, info, warn } from "@tauri-apps/plugin-log";

export async function logInfo(message: string): Promise<void> {
  try {
    await info(message);
  } catch {
    // Ignore outside Tauri runtime
  }
}

export async function logWarn(message: string): Promise<void> {
  try {
    await warn(message);
  } catch {
    // Ignore outside Tauri runtime
  }
}

export async function logError(message: string): Promise<void> {
  try {
    await error(message);
  } catch {
    // Ignore outside Tauri runtime
  }
}

export async function logDebug(message: string): Promise<void> {
  try {
    await debug(message);
  } catch {
    // Ignore outside Tauri runtime
  }
}

let errorListenersInstalled = false;

export function setupGlobalErrorLogging(): void {
  if (errorListenersInstalled || typeof window === "undefined") return;
  errorListenersInstalled = true;

  window.addEventListener("error", (event) => {
    const location = event.filename
      ? ` (${event.filename}:${event.lineno}:${event.colno})`
      : "";
    void logError(`Yakalanmamış UI hatası: ${event.message}${location}`);
  });

  window.addEventListener("unhandledrejection", (event) => {
    const reason =
      event.reason instanceof Error
        ? `${event.reason.message}\n${event.reason.stack ?? ""}`
        : String(event.reason);
    void logError(`İşlenmemiş Promise hatası: ${reason}`);
  });
}
