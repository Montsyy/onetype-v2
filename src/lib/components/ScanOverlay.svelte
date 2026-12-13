<script lang="ts">
  import { onMount } from "svelte";
  import { UserError } from "../errors";
  import { t } from "../i18n/i18n.svelte";
  import { fade, fly } from "../motion";
  import { createFrameDecoder } from "../qr/decoder";
  import { scanner } from "../stores/scanner.svelte";
  import Icon from "./Icon.svelte";

  const INTERVAL = 120;

  let video: HTMLVideoElement | undefined = $state();
  let ready = $state(false);
  let hint = $state<string | null>(null);

  function cameraError(error: unknown): UserError {
    const name = (error as { name?: string } | null)?.name ?? "";
    if (["NotAllowedError", "PermissionDeniedError", "SecurityError"].includes(name)) {
      return new UserError(t("scan.denied"), "permission");
    }
    if (["NotFoundError", "DevicesNotFoundError", "OverconstrainedError"].includes(name)) {
      return new UserError(t("scan.notFound"));
    }
    if (["NotReadableError", "TrackStartError", "AbortError"].includes(name)) {
      return new UserError(t("scan.busy"));
    }
    const detail = (error as { message?: string } | null)?.message;
    return new UserError(detail ? t("scan.failedDetail", { detail }) : t("scan.failed"));
  }

  async function openCamera(): Promise<MediaStream> {
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new UserError(t("scan.unavailable"));
    }
    try {
      return await navigator.mediaDevices.getUserMedia({
        audio: false,
        video: { facingMode: { ideal: "environment" }, width: { ideal: 1280 }, height: { ideal: 720 } },
      });
    } catch (error) {
      throw cameraError(error);
    }
  }

  onMount(() => {
    let stream: MediaStream | null = null;
    let timer = 0;
    let hintTimer = 0;
    let stopped = false;

    function stop() {
      stopped = true;
      window.clearTimeout(timer);
      window.clearTimeout(hintTimer);
      stream?.getTracks().forEach((track) => track.stop());
      stream = null;
      if (video) video.srcObject = null;
    }

    function showHint(text: string) {
      hint = text;
      window.clearTimeout(hintTimer);
      hintTimer = window.setTimeout(() => (hint = null), 2500);
    }

    async function start() {
      const [media, decode] = await Promise.all([openCamera(), createFrameDecoder()]);
      if (stopped || !video) {
        media.getTracks().forEach((track) => track.stop());
        return;
      }
      stream = media;
      video.srcObject = media;
      await video.play().catch(() => undefined);
      ready = true;

      const tick = async () => {
        if (stopped || !video) return;
        let text: string | null = null;
        if (video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
          text = await decode(video).catch(() => null);
        }
        if (stopped) return;
        if (text) {
          if (scanner.accepts(text)) {
            navigator.vibrate?.(40);
            stop();
            scanner.finish(text);
            return;
          }
          showHint(t("scan.foreign"));
        }
        timer = window.setTimeout(tick, INTERVAL);
      };
      void tick();
    }

    start().catch((error) => {
      if (stopped) return;
      stop();
      scanner.fail(error);
    });

    return stop;
  });
  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    scanner.cancel();
  }
</script>

<svelte:window {onkeydown} />

<div
  class="fixed inset-0 z-[100] overflow-hidden bg-black text-white"
  role="dialog"
  aria-modal="true"
  aria-label={t("scan.label")}
  transition:fade={{ duration: 200 }}
>
  <video
    bind:this={video}
    class="absolute inset-0 h-full w-full object-cover"
    autoplay
    muted
    playsinline
    data-testid="scan-video"
  ></video>
  <div class="absolute inset-0 flex flex-col items-center justify-between px-6 py-10">
    <p class="relative z-10 rounded-full bg-black/60 px-4 py-2 text-center text-sm">
      {ready ? t("scan.aim") : t("scan.opening")}
    </p>
    <div class="ot-scan-frame relative aspect-square w-64 max-w-[80vw] overflow-hidden rounded-3xl border-2 border-white/90">
      {#if ready}
        <span class="ot-scan-line" aria-hidden="true" in:fade></span>
      {/if}
    </div>
    <div class="relative z-10 flex flex-col items-center gap-3">
      {#if hint}
        <p
          class="rounded-full bg-amber-400 px-4 py-2 text-center text-xs font-medium text-zinc-950"
          role="status"
          in:fly={{ y: 10, duration: 200 }}
          out:fade={{ duration: 150 }}
        >
          {hint}
        </p>
      {/if}
      <button
        type="button"
        class="ot-press flex items-center gap-2 rounded-full bg-white px-6 py-3 text-sm font-semibold text-zinc-900 shadow-lg"
        onclick={() => scanner.cancel()}
      >
        <Icon name="x" class="h-4 w-4" />
        {t("common.cancel")}
      </button>
    </div>
  </div>
</div>
