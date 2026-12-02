<script lang="ts">
    let { laravelVersion }: { laravelVersion: string } = $props();
</script>

<div
    class="relative flex min-h-screen flex-col items-center justify-center bg-white text-[#706f6c]"
>
    <main class="flex flex-col items-center gap-4">
        <h1 class="text-2xl font-semibold text-[#1b1b18]">MyTube</h1>
        <p class="text-sm">
            A self-hostable archive for online video metadata and local media files.
        </p>
    </main>

    <footer class="absolute inset-x-0 bottom-6 flex items-center justify-center gap-4">
        <span class="text-[11px]">Laravel for Rust v{laravelVersion}</span>
        <a
            href="https://laravel.com/rust/docs"
            target="_blank"
            class="text-[11px] font-medium text-zinc-450 underline decoration-zinc-500/30 underline-offset-4 transition hover:decoration-zinc-500"
        >
            Documentation
        </a>
    </footer>
</div>
