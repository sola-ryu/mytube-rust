<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import ChannelCard from '../components/ChannelCard.svelte';
    import EmptyState from '../components/EmptyState.svelte';
    import PlaylistCard from '../components/PlaylistCard.svelte';
    import VideoCard from '../components/VideoCard.svelte';
    import Layout from '../layouts/Layout.svelte';
    import type { Channel, Playlist, Video } from '../types/index';

    let {
        videos,
        playlists,
        channels,
    }: { videos: Video[]; playlists: Playlist[]; channels: Channel[] } = $props();
</script>

<Layout>
    <section>
        <div class="mb-4 flex items-baseline justify-between">
            <h1 class="text-xl font-semibold">Recent videos</h1>
            <Link href="/videos" class="text-sm text-red-600 hover:underline dark:text-red-400">View all →</Link>
        </div>
        {#if videos.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each videos as video (video.uuid)}
                    <VideoCard {video} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No videos in the archive yet." />
        {/if}
    </section>

    <section class="mt-10">
        <div class="mb-4 flex items-baseline justify-between">
            <h2 class="text-xl font-semibold">Recent playlists</h2>
            <Link href="/playlists" class="text-sm text-red-600 hover:underline dark:text-red-400">View all →</Link>
        </div>
        {#if playlists.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each playlists as playlist (playlist.uuid)}
                    <PlaylistCard {playlist} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No playlists in the archive yet." />
        {/if}
    </section>

    <section class="mt-10">
        <div class="mb-4 flex items-baseline justify-between">
            <h2 class="text-xl font-semibold">Recent channels</h2>
            <Link href="/channels" class="text-sm text-red-600 hover:underline dark:text-red-400">View all →</Link>
        </div>
        {#if channels.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each channels as channel (channel.uuid)}
                    <ChannelCard {channel} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No channels in the archive yet." />
        {/if}
    </section>
</Layout>
