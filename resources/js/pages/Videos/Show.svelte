<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import DeleteButton from '../../components/DeleteButton.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import FavoriteButton from '../../components/FavoriteButton.svelte';
    import PlaylistCard from '../../components/PlaylistCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import { formatBytes, formatDate, formatDuration, sourceLabel } from '../../lib/format';
    import type { FileView, Playlist, Video } from '../../types/index';

    let {
        video,
        files,
        playlist,
        playlists,
        is_favorite,
        embed_url,
        stream_url,
        source_link,
        description_html,
    }: {
        video: Video;
        files: FileView[];
        playlist: Playlist | null;
        playlists: Playlist[];
        is_favorite: boolean;
        embed_url: string | null;
        stream_url: string | null;
        source_link: string | null;
        description_html: string;
    } = $props();

    let poster = $derived(video.poster_url ?? video.thumbnail_url ?? undefined);

    $effect(() => {
        // Keep the current playlist item in view.
        document.getElementById('current-playlist-item')?.scrollIntoView({ block: 'nearest' });
    });
</script>

<Layout>
    <div class={playlist ? 'grid gap-6 lg:grid-cols-3' : ''}>
        <div class={playlist ? 'lg:col-span-2' : ''}>
            {#if stream_url}
                <!-- svelte-ignore a11y_media_has_caption -->
                <video
                    controls
                    src={stream_url}
                    {poster}
                    preload="metadata"
                    class="aspect-video w-full rounded-xl bg-black"
                >
                    Your browser does not support the video element.
                </video>
            {:else if embed_url}
                <div
                    class="overflow-hidden rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
                >
                    <div class="border-b border-zinc-200 px-4 py-2 text-xs text-zinc-500 dark:border-zinc-800 dark:text-zinc-400">
                        No local file in the archive — playing the external embed from {sourceLabel(
                            video.source_type,
                        )}
                    </div>
                    <iframe
                        src={embed_url}
                        title={video.title}
                        allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share"
                        allowfullscreen
                        class="aspect-video w-full"
                    ></iframe>
                </div>
            {:else}
                <EmptyState message="No playable file or embed for this video." />
            {/if}

            <h1 class="mt-4 text-xl font-semibold">{video.title}</h1>

            <div class="mt-3 flex flex-wrap items-center gap-3">
                {#if video.channel}
                    <Link href={`/channels/${video.channel.uuid}`} class="flex items-center gap-2">
                        {#if video.channel.thumbnail_url}
                            <img
                                src={video.channel.thumbnail_url}
                                alt=""
                                class="h-8 w-8 rounded-full object-cover"
                            />
                        {/if}
                        <span class="text-sm font-medium hover:underline">{video.channel.title}</span>
                    </Link>
                {/if}
                <FavoriteButton kind="video" uuid={video.uuid} isFavorite={is_favorite} />
                {#if source_link}
                    <a
                        href={source_link}
                        target="_blank"
                        rel="noopener noreferrer"
                        class="text-sm text-red-600 hover:underline dark:text-red-400"
                    >
                        Watch on {sourceLabel(video.source_type)} ↗
                    </a>
                {/if}
            </div>

            <DeleteButton
                action={`/videos/${video.uuid}`}
                options={[{ key: 'files', label: 'Also delete the local files from disk' }]}
                confirmTitle="Delete this video from the archive?"
            />

            <p class="mt-3 text-sm text-zinc-500 dark:text-zinc-400">
                {#if video.published_at}
                    {formatDate(video.published_at)} ·
                {/if}
                {#if video.duration}
                    {formatDuration(video.duration)} ·
                {/if}
                {video.visibility}
                {#if video.is_livestream}
                    · Livestream
                {/if}
            </p>

            {#if description_html}
                <div
                    class="mt-4 rounded-xl border border-zinc-200 bg-white p-4 text-sm whitespace-pre-wrap dark:border-zinc-800 dark:bg-zinc-900"
                >
                    {@html description_html}
                </div>
            {/if}

            {#if files.length > 0}
                <section class="mt-6">
                    <h2 class="mb-3 text-lg font-medium">Files</h2>
                    <ul
                        class="divide-y divide-zinc-200 rounded-xl border border-zinc-200 bg-white dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900"
                    >
                        {#each files as file (file.id)}
                            <li class="flex flex-wrap items-center gap-3 px-4 py-2.5 text-sm">
                                <span class="font-medium">
                                    {#if file.height}
                                        {file.height}p
                                    {:else}
                                        File
                                    {/if}
                                </span>
                                <span class="text-zinc-500 dark:text-zinc-400">{file.mime_type}</span>
                                {#if file.size}
                                    <span class="text-zinc-500 dark:text-zinc-400">{formatBytes(file.size)}</span>
                                {/if}
                                {#if file.url}
                                    <a
                                        href={file.url}
                                        download
                                        class="ml-auto text-red-600 hover:underline dark:text-red-400"
                                    >
                                        Download
                                    </a>
                                {/if}
                            </li>
                        {/each}
                    </ul>
                </section>
            {/if}

            {#if playlists.length > 0}
                <section class="mt-8">
                    <h2 class="mb-3 text-lg font-medium">Also in playlists</h2>
                    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
                        {#each playlists as related (related.uuid)}
                            <PlaylistCard playlist={related} />
                        {/each}
                    </div>
                </section>
            {/if}
        </div>

        {#if playlist}
            <aside class="lg:col-span-1">
                <div
                    class="rounded-xl border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
                >
                    <div class="border-b border-zinc-200 px-4 py-3 dark:border-zinc-800">
                        <Link
                            href={`/playlists/${playlist.uuid}`}
                            class="font-medium hover:text-red-600 dark:hover:text-red-400"
                        >
                            {playlist.title}
                        </Link>
                        {#if playlist.items}
                            <p class="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                                {playlist.items.length}
                                {playlist.items.length === 1 ? 'video' : 'videos'}
                            </p>
                        {/if}
                    </div>
                    {#if playlist.items}
                        <ol class="max-h-[32rem] overflow-y-auto">
                            {#each playlist.items as item (item.id)}
                                {@const itemVideo = item.video}
                                {#if itemVideo}
                                    <li
                                        id={itemVideo.uuid === video.uuid
                                            ? 'current-playlist-item'
                                            : undefined}
                                        class={itemVideo.uuid === video.uuid
                                            ? 'bg-red-50 dark:bg-red-950/40'
                                            : ''}
                                    >
                                        <Link
                                            href={`/videos/${itemVideo.uuid}?playlist=${playlist.uuid}`}
                                            class="flex items-center gap-3 px-4 py-2.5 hover:bg-zinc-50 dark:hover:bg-zinc-800"
                                        >
                                            <span
                                                class="w-5 shrink-0 text-right text-xs text-zinc-400"
                                            >
                                                {item.position + 1}
                                            </span>
                                            {#if itemVideo.thumbnail_url}
                                                <img
                                                    src={itemVideo.thumbnail_url}
                                                    alt=""
                                                    loading="lazy"
                                                    class="h-10 w-16 shrink-0 rounded object-cover"
                                                />
                                            {/if}
                                            <span class="line-clamp-2 min-w-0 text-sm">
                                                {itemVideo.title}
                                            </span>
                                        </Link>
                                    </li>
                                {/if}
                            {/each}
                        </ol>
                    {/if}
                </div>
            </aside>
        {/if}
    </div>
</Layout>
