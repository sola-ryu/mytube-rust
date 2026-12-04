<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import DeleteButton from '../../components/DeleteButton.svelte';
    import FavoriteButton from '../../components/FavoriteButton.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import { formatDate, formatDuration } from '../../lib/format';
    import type { Paginator, Playlist, PlaylistItem } from '../../types/index';

    let {
        playlist,
        items,
        is_favorite,
    }: {
        playlist: Playlist;
        items: Paginator<PlaylistItem>;
        is_favorite: boolean;
    } = $props();
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
            <h1 class="text-xl font-semibold">{playlist.title}</h1>
            <p class="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
                {items.total}
                {items.total === 1 ? 'video' : 'videos'}
                {#if playlist.channel}
                    · by
                    <Link href={`/channels/${playlist.channel.uuid}`} class="hover:underline">
                        {playlist.channel.title}
                    </Link>
                {/if}
            </p>
        </div>
        <FavoriteButton kind="playlist" uuid={playlist.uuid} isFavorite={is_favorite} />
    </div>

    <div class="mb-6">
        <DeleteButton
            action={`/playlists/${playlist.uuid}`}
            options={[
                { key: 'videos', label: 'Also delete the videos in this playlist' },
                { key: 'files', label: 'Also delete their local files from disk' },
            ]}
            confirmTitle="Delete this playlist from the archive?"
        />
    </div>

    {#if playlist.description}
        <p class="mb-6 max-w-3xl text-sm whitespace-pre-wrap text-zinc-600 dark:text-zinc-300">
            {playlist.description}
        </p>
    {/if}

    {#if items.data.length > 0}
        <ol
            class="divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900"
        >
            {#each items.data as item (item.id)}
                {@const itemVideo = item.video}
                {#if itemVideo}
                    <li>
                        <Link
                            href={`/videos/${itemVideo.uuid}?playlist=${playlist.uuid}`}
                            class="flex items-center gap-4 px-4 py-3 hover:bg-zinc-50 dark:hover:bg-zinc-800"
                        >
                            <span class="w-6 shrink-0 text-right text-sm text-zinc-400">
                                {item.position + 1}
                            </span>
                            {#if itemVideo.thumbnail_url}
                                <img
                                    src={itemVideo.thumbnail_url}
                                    alt=""
                                    loading="lazy"
                                    class="h-12 w-20 shrink-0 rounded object-cover"
                                />
                            {:else}
                                <div
                                    class="flex h-12 w-20 shrink-0 items-center justify-center rounded bg-zinc-200 text-zinc-400 dark:bg-zinc-700"
                                >
                                    ▶
                                </div>
                            {/if}
                            <div class="min-w-0">
                                <p class="line-clamp-2 text-sm font-medium">{itemVideo.title}</p>
                                <p class="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                                    {#if itemVideo.channel}
                                        {itemVideo.channel.title} ·
                                    {/if}
                                    {#if itemVideo.published_at}
                                        {formatDate(itemVideo.published_at)} ·
                                    {/if}
                                    {#if itemVideo.duration}
                                        {formatDuration(itemVideo.duration)}
                                    {/if}
                                </p>
                            </div>
                        </Link>
                    </li>
                {/if}
            {/each}
        </ol>
        <Pagination links={items.links} />
    {:else}
        <p
            class="rounded-xl border border-dashed border-zinc-300 px-4 py-8 text-center text-sm text-zinc-500 dark:border-zinc-700 dark:text-zinc-400"
        >
            This playlist has no videos.
        </p>
    {/if}
</Layout>
