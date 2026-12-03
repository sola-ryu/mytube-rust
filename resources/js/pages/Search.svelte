<script lang="ts">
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
        q,
    }: { videos: Video[]; playlists: Playlist[]; channels: Channel[]; q: string } = $props();
</script>

<Layout>
    <h1 class="mb-6 text-xl font-semibold">
        {#if q}
            Results for “{q}”
        {:else}
            Search
        {/if}
    </h1>

    <section>
        <h2 class="mb-4 text-lg font-medium">Videos</h2>
        {#if videos.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each videos as video (video.uuid)}
                    <VideoCard {video} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No available videos" />
        {/if}
    </section>

    <section class="mt-10">
        <h2 class="mb-4 text-lg font-medium">Playlists</h2>
        {#if playlists.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each playlists as playlist (playlist.uuid)}
                    <PlaylistCard {playlist} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No available playlists" />
        {/if}
    </section>

    <section class="mt-10">
        <h2 class="mb-4 text-lg font-medium">Channels</h2>
        {#if channels.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each channels as channel (channel.uuid)}
                    <ChannelCard {channel} />
                {/each}
            </div>
        {:else}
            <EmptyState message="No available channels" />
        {/if}
    </section>
</Layout>
