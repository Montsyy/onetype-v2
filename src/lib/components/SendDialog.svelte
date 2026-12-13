<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import QRCode from "qrcode";
  import type { NoteEntry } from "../api/notes";
  import {
    onSendEvent,
    qrPayload,
    setMulticast,
    startSend,
    stopSend,
    type SendEvent,
    type SendInfo,
  } from "../api/transfer";
  import { errorMessage } from "../errors";
  import { formatSize } from "../format";
  import { isAndroid } from "../platform";
  import { workspace } from "../stores/workspace.svelte";
  import Icon from "./Icon.svelte";

  let { initialPaths = [], onclose }: { initialPaths?: string[]; onclose: () => void } = $props();

  type Phase = "select" | "starting" | "waiting" | "finished";

  const collator = new Intl.Collator("id", { numeric: true, sensitivity: "base" });
  const selected = new SvelteSet<string>(untrack(() => initialPaths));

  let phase = $state<Phase>("select");
  let filter = $state("");
  let info = $state<SendInfo | null>(null);
  let qr = $state("");
  let status = $state<SendEvent | null>(null);
  let error = $state<string | null>(null);
  let now = $state(Date.now());

  const groups = $derived.by(() => {
    const query = filter.trim().toLowerCase();
    const order = ["", ...workspace.folderOrder.map((folder) => folder.rel)];
    return order
      .map((rel) => ({
        rel,
        notes: (workspace.noteChildren.get(rel) ?? [])
          .filter((note) => !query || note.name.toLowerCase().includes(query) || rel.toLowerCase().includes(query))
          .sort((a, b) => collator.compare(a.name, b.name)),
      }))
      .filter((group) => group.notes.length > 0);
  });

  const chosen = $derived(workspace.notes.filter((note) => selected.has(note.path)));
  const totalSize = $derived(chosen.reduce((sum, note) => sum + note.size, 0));
  const remaining = $derived(info ? Math.max(0, Math.round((info.expiresAt - now) / 1000)) : 0);
  const countdown = $derived(`${Math.floor(remaining / 60)}:${String(remaining % 60).padStart(2, "0")}`);
  const formattedCode = $derived(info ? `${info.code.slice(0, 3)} ${info.code.slice(3)}` : "");

  const statusText = $derived.by(() => {
    if (!status) return "Menunggu penerima memindai QR atau memasukkan kode.";
    switch (status.state) {
      case "connected":
        return `Terhubung dengan ${status.peer ?? "penerima"}.`;
      case "sending":
        return `Mengirim ${status.sent} dari ${status.total} file...`;
      case "completed":
        return `Selesai. ${status.total} file terkirim ke ${status.peer ?? "penerima"}.`;
      case "expired":
        return "Kode kedaluwarsa. Buat kode baru untuk mengirim lagi.";
      case "blocked":
        return "Terlalu banyak percobaan kode yang salah. Sesi dihentikan demi keamanan.";
      default:
        return "Pengiriman dihentikan.";
    }
  });

  function toggle(note: NoteEntry) {
    if (selected.has(note.path)) selected.delete(note.path);
    else selected.add(note.path);
  }

  function toggleGroup(notes: NoteEntry[]) {
    const all = notes.every((note) => selected.has(note.path));
    for (const note of notes) {
      if (all) selected.delete(note.path);
      else selected.add(note.path);
    }
  }

  async function begin() {
    if (selected.size === 0 || phase === "starting") return;
    error = null;
    phase = "starting";
    try {
      if (!(await workspace.flush())) throw new Error("File yang sedang dibuka gagal disimpan.");
      const paths = chosen.map((note) => note.path);
      const started = await startSend(paths);
      qr = await QRCode.toDataURL(qrPayload(started), {
        margin: 1,
        width: 480,
        errorCorrectionLevel: "M",
        color: { dark: "#000000", light: "#ffffff" },
      });
      info = started;
      status = null;
      now = Date.now();
      phase = "waiting";
    } catch (problem) {
      error = errorMessage(problem);
      phase = "select";
    }
  }

  function close() {
    if (phase === "waiting" || phase === "starting") {
      phase = "finished";
      void stopSend();
    }
    onclose();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") close();
  }

  onMount(() => {
    setMulticast(true);
    const timer = setInterval(() => (now = Date.now()), 1000);
    let unlisten: (() => void) | undefined;
    let disposed = false;
    onSendEvent((event) => {
      if (!info || event.sessionId !== info.sessionId) return;
      status = event;
      if (["completed", "expired", "blocked", "cancelled"].includes(event.state)) phase = "finished";
    }).then((off) => {
      if (disposed) off();
      else unlisten = off;
    });
    return () => {
      disposed = true;
      clearInterval(timer);
      unlisten?.();
      if (phase === "waiting") void stopSend();
      setMulticast(false);
    };
  });
</script>

<svelte:window {onkeydown} />

<div class="fixed inset-0 z-40 flex items-end justify-center bg-black/40 sm:items-center sm:p-4" role="presentation">
  <div
    class="flex max-h-[92vh] w-full max-w-md flex-col rounded-t-2xl bg-white shadow-xl sm:rounded-2xl dark:bg-zinc-900"
    role="dialog"
    aria-modal="true"
    aria-labelledby="send-title"
  >
    <div class="flex items-center gap-2 border-b border-zinc-200 px-5 py-3 dark:border-zinc-800">
      <Icon name="send" class="h-5 w-5 text-sky-600" />
      <h2 id="send-title" class="flex-1 text-base font-semibold">Kirim via LAN</h2>
      <button type="button" class="rounded-md p-1.5 text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800" aria-label="Tutup" onclick={close}>
        <Icon name="x" class="h-4 w-4" />
      </button>
    </div>

    {#if phase === "select" || phase === "starting"}
      <div class="space-y-3 px-5 pt-4">
        <p class="text-sm text-zinc-600 dark:text-zinc-400">Pilih file yang akan dikirim. Struktur folder ikut terkirim.</p>
        <div class="relative">
          <Icon name="search" class="pointer-events-none absolute top-1/2 left-2.5 h-4 w-4 -translate-y-1/2 text-zinc-400" />
          <input
            type="search"
            bind:value={filter}
            placeholder="Saring file..."
            class="w-full rounded-lg border border-zinc-200 bg-white py-1.5 pr-3 pl-8 text-sm outline-none focus:border-sky-500 dark:border-zinc-700 dark:bg-zinc-950"
          />
        </div>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto px-3 py-3" data-testid="send-list">
        {#each groups as group (group.rel)}
          {@const all = group.notes.every((note) => selected.has(note.path))}
          <div class="mb-2">
            <label class="flex items-center gap-2 rounded-md px-2 py-1.5 text-xs font-semibold text-zinc-500 hover:bg-zinc-100 dark:hover:bg-zinc-800">
              <input type="checkbox" class="h-4 w-4 accent-sky-600" checked={all} onchange={() => toggleGroup(group.notes)} />
              <Icon name={group.rel ? "folder" : "folderOpen"} class="h-4 w-4 {group.rel ? 'text-amber-500' : 'text-sky-600'}" />
              <span class="truncate">{workspace.folderLabel(group.rel)}</span>
            </label>
            {#each group.notes as note (note.path)}
              <label class="flex items-center gap-2 rounded-md py-1.5 pr-2 pl-8 text-sm hover:bg-zinc-100 dark:hover:bg-zinc-800">
                <input type="checkbox" class="h-4 w-4 accent-sky-600" checked={selected.has(note.path)} onchange={() => toggle(note)} />
                <span class="min-w-0 flex-1 truncate">{note.name}</span>
                <span class="shrink-0 text-[11px] text-zinc-400">{formatSize(note.size)}</span>
              </label>
            {/each}
          </div>
        {:else}
          <p class="px-2 py-8 text-center text-sm text-zinc-500">Tidak ada file untuk dikirim.</p>
        {/each}
      </div>

      {#if error}
        <p class="mx-5 mb-2 rounded-lg bg-red-50 px-3 py-2 text-sm text-red-700 dark:bg-red-950/50 dark:text-red-300">{error}</p>
      {/if}

      <div class="flex items-center gap-3 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
        <span class="flex-1 text-xs text-zinc-500">{chosen.length} file · {formatSize(totalSize)}</span>
        <button
          type="button"
          class="flex items-center gap-1.5 rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
          disabled={chosen.length === 0 || phase === "starting"}
          onclick={begin}
        >
          <Icon name="qr" class="h-4 w-4" />
          {phase === "starting" ? "Menyiapkan..." : "Buat kode"}
        </button>
      </div>
    {:else if info}
      <div class="min-h-0 flex-1 overflow-y-auto px-5 py-4">
        <div class="flex flex-col items-center text-center">
          {#if phase === "waiting"}
            <img src={qr} alt="Kode QR pengiriman" class="h-52 w-52 rounded-lg border border-zinc-200 bg-white p-1.5 dark:border-zinc-700" />
          {/if}
          <p class="mt-3 text-xs font-medium tracking-wide text-zinc-500 uppercase">Kode penerima</p>
          <p class="font-mono text-4xl font-semibold tracking-[0.2em] {phase === 'waiting' ? '' : 'text-zinc-400 line-through'}" data-testid="send-code">
            {formattedCode}
          </p>
          {#if phase === "waiting"}
            <p class="mt-1 flex items-center gap-1 text-xs text-zinc-500">
              <Icon name="clock" class="h-3.5 w-3.5" /> Berlaku {countdown} lagi, untuk satu penerima
            </p>
          {/if}
        </div>

        <div
          class="mt-4 flex items-start gap-2 rounded-lg px-3 py-2.5 text-sm {status?.state === 'completed'
            ? 'bg-emerald-50 text-emerald-800 dark:bg-emerald-950/50 dark:text-emerald-300'
            : status && ['expired', 'blocked', 'cancelled'].includes(status.state)
              ? 'bg-amber-50 text-amber-800 dark:bg-amber-950/50 dark:text-amber-300'
              : 'bg-zinc-100 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300'}"
          aria-live="polite"
        >
          {#if phase === "waiting"}
            <span class="mt-1.5 h-2 w-2 shrink-0 animate-pulse rounded-full bg-sky-500"></span>
          {:else}
            <Icon name={status?.state === "completed" ? "check" : "alert"} class="mt-0.5 h-4 w-4 shrink-0" />
          {/if}
          <span data-testid="send-status">{statusText}</span>
        </div>

        {#if status && status.total > 0 && phase === "waiting"}
          <div class="mt-2 h-1.5 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
            <div class="h-full bg-sky-500 transition-all" style:width="{(status.sent / status.total) * 100}%"></div>
          </div>
        {/if}

        <dl class="mt-4 grid grid-cols-[auto_1fr] gap-x-3 gap-y-1 text-xs">
          <dt class="text-zinc-500">Perangkat</dt>
          <dd class="truncate">{info.device}</dd>
          <dt class="text-zinc-500">Alamat</dt>
          <dd class="font-mono">{info.ip}:{info.port}</dd>
          {#if info.ips.length > 1}
            <dt class="text-zinc-500">Alternatif</dt>
            <dd class="font-mono break-all">{info.ips.slice(1).join(", ")}</dd>
          {/if}
          <dt class="text-zinc-500">File</dt>
          <dd>{info.files.length} file · {formatSize(info.files.reduce((sum, file) => sum + file.size, 0))}</dd>
        </dl>

        <p class="mt-4 flex gap-2 text-xs text-zinc-500">
          <Icon name="wifi" class="h-4 w-4 shrink-0" />
          {#if isAndroid}
            Pastikan kedua perangkat terhubung ke Wi-Fi atau hotspot yang sama.
          {:else}
            Pastikan kedua perangkat di Wi-Fi yang sama. Jika penerima tidak menemukan laptop ini, izinkan OneType di Windows Firewall untuk jaringan Private.
          {/if}
        </p>
      </div>

      <div class="flex justify-end gap-2 border-t border-zinc-200 px-5 py-3 dark:border-zinc-800">
        {#if phase === "waiting"}
          <button
            type="button"
            class="rounded-lg border border-zinc-300 px-4 py-2 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
            onclick={close}
          >
            Hentikan
          </button>
        {:else}
          <button
            type="button"
            class="rounded-lg px-4 py-2 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800"
            onclick={() => {
              phase = "select";
              info = null;
              status = null;
            }}
          >
            Ubah pilihan
          </button>
          <button
            type="button"
            class="rounded-lg bg-sky-600 px-4 py-2 text-sm font-medium text-white hover:bg-sky-700"
            onclick={status?.state === "completed" ? close : begin}
          >
            {status?.state === "completed" ? "Selesai" : "Buat kode baru"}
          </button>
        {/if}
      </div>
    {/if}
  </div>
</div>
