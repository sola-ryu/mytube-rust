<script lang="ts">
    import { router } from '@inertiajs/svelte';

    let {
        kind,
        uuid,
        isFavorite,
    }: {
        kind: 'video' | 'playlist' | 'channel';
        uuid: string;
        isFavorite: boolean;
    } = $props();

    const endpoints = {
        video: '/favorites/toggleVideo',
        playlist: '/favorites/togglePlaylist',
        channel: '/favorites/toggleChannel',
    } as const;

    function toggle() {
        router.post(
            endpoints[kind],
            { uuid, value: !isFavorite },
            { preserveScroll: true },
        );
    }
</script>

<button
    type="button"
    onclick={toggle}
    aria-pressed={isFavorite}
    class={isFavorite
        ? 'rounded-lg bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-700'
        : 'rounded-lg border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800'}
>
    {#if isFavorite}
        ★ Favorited
    {:else}
        ☆ Favorite
    {/if}
</button>
