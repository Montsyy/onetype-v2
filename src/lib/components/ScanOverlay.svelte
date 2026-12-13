<script lang="ts">
  import { stopScan } from "../api/transfer";
  import Icon from "./Icon.svelte";
</script>

<div class="fixed inset-0 z-[60] flex flex-col items-center justify-between px-6 py-10 text-white">
  <p class="relative z-10 rounded-full bg-black/60 px-4 py-2 text-center text-sm">Arahkan kamera ke kode QR di perangkat pengirim</p>
  <div class="ot-scan-frame h-64 w-64 rounded-3xl border-2 border-white/90"></div>
  <button
    type="button"
    class="relative z-10 flex items-center gap-2 rounded-full bg-white px-6 py-3 text-sm font-semibold text-zinc-900 shadow-lg"
    onclick={() => stopScan()}
  >
    <Icon name="x" class="h-4 w-4" />
    Batal
  </button>
</div>
