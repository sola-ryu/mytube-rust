<script lang="ts">
    import { Link, router, usePage } from '@inertiajs/svelte';
    import type { Snippet } from 'svelte';
    import type { SharedProps } from '../types/index';

    let { children }: { children: Snippet } = $props();

    const page = usePage<SharedProps>();
    let user = $derived(page.props.auth?.user ?? null);
    let status = $derived(page.props.status ?? null);
    let url = $derived(page.url);
    let searchQuery = $derived((page.props.q as string | undefined) ?? '');

    let dark = $state(false);
    let statusDismissed = $state(false);

    $effect(() => {
        const stored = localStorage.getItem('mytube-theme');
        dark = stored ? stored === 'dark' : window.matchMedia('(prefers-color-scheme: dark)').matches;
        document.documentElement.classList.toggle('dark', dark);
    });

    function toggleTheme() {
        dark = !dark;
        document.documentElement.classList.toggle('dark', dark);
        localStorage.setItem('mytube-theme', dark ? 'dark' : 'light');
    }

    function onSearch(event: SubmitEvent) {
        event.preventDefault();
        const form = event.target as HTMLFormElement;
        const q = new FormData(form).get('q') as string;
        router.get('/search', q ? { q } : {}, { preserveState: true });
    }

    function navClass(active: boolean) {
        return active
            ? 'text-zinc-900 dark:text-white font-medium'
            : 'text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-white';
    }
</script>

<div class="min-h-screen bg-zinc-50 text-zinc-900 dark:bg-zinc-950 dark:text-zinc-100">
    <header
        class="sticky top-0 z-10 border-b border-zinc-200 bg-white/90 backdrop-blur dark:border-zinc-800 dark:bg-zinc-950/90"
    >
        <div class="mx-auto flex max-w-7xl flex-wrap items-center gap-x-6 gap-y-2 px-4 py-3">
            <Link href="/" class="text-lg font-bold tracking-tight">
                <span class="text-red-600">My</span>Tube
            </Link>
            <nav class="flex items-center gap-4 text-sm">
                <Link href="/videos" class={navClass(url.startsWith('/videos'))}>Videos</Link>
                <Link href="/channels" class={navClass(url.startsWith('/channels'))}>Channels</Link>
                <Link href="/playlists" class={navClass(url.startsWith('/playlists'))}>Playlists</Link>
                {#if user}
                    <Link href="/favorites" class={navClass(url.startsWith('/favorites'))}>Favorites</Link>
                {/if}
                {#if user?.role === 'admin'}
                    <Link href="/admin" class={navClass(url.startsWith('/admin'))}>Admin</Link>
                {/if}
            </nav>
            <form onsubmit={onSearch} class="ml-auto flex items-center gap-2">
                <input
                    type="search"
                    name="q"
                    value={searchQuery}
                    placeholder="Search the archive…"
                    aria-label="Search"
                    class="w-44 rounded-lg border border-zinc-300 bg-white px-3 py-1.5 text-sm outline-none placeholder:text-zinc-400 focus:border-red-500 focus:ring-1 focus:ring-red-500 sm:w-56 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
                />
            </form>
            <button
                type="button"
                onclick={toggleTheme}
                aria-label={dark ? 'Switch to light mode' : 'Switch to dark mode'}
                class="rounded-lg border border-zinc-300 px-2.5 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
            >
                {#if dark}
                    ☀
                {:else}
                    ☾
                {/if}
            </button>
            {#if user}
                <span class="text-sm text-zinc-600 dark:text-zinc-300">{user.name}</span>
                <Link
                    href="/logout"
                    method="post"
                    as="button"
                    class="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                >
                    Log out
                </Link>
            {:else}
                <Link
                    href="/login"
                    class="rounded-lg bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-700"
                >
                    Log in
                </Link>
            {/if}
        </div>
    </header>

    {#if status && !statusDismissed}
        <div class="border-b border-amber-200 bg-amber-50 px-4 py-2 text-sm text-amber-900 dark:border-amber-900 dark:bg-amber-950 dark:text-amber-200">
            <div class="mx-auto flex max-w-7xl items-center justify-between gap-4">
                <span>{status}</span>
                <button
                    type="button"
                    onclick={() => (statusDismissed = true)}
                    aria-label="Dismiss"
                    class="text-lg leading-none"
                >
                    ×
                </button>
            </div>
        </div>
    {/if}

    <main class="mx-auto max-w-7xl px-4 py-6">
        {@render children()}
    </main>

    <footer class="border-t border-zinc-200 py-6 text-center text-xs text-zinc-400 dark:border-zinc-800">
        MyTube — a self-hosted archive for online video
    </footer>
</div>
