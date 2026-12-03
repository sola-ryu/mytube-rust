<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import type { PaginatorLink } from '../types/index';

    let { links }: { links: PaginatorLink[] } = $props();
</script>

{#if links.length > 3}
    <nav class="mt-6 flex flex-wrap items-center justify-center gap-1" aria-label="Pagination">
        {#each links as link (link.label)}
            {#if link.url}
                <Link
                    href={link.url}
                    preserveScroll
                    class={link.active
                        ? 'rounded-lg bg-red-600 px-3 py-1.5 text-sm font-medium text-white'
                        : 'rounded-lg border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800'}
                >
                    {@html link.label}
                </Link>
            {:else}
                <span
                    class="rounded-lg border border-zinc-200 px-3 py-1.5 text-sm text-zinc-400 dark:border-zinc-800"
                >
                    {@html link.label}
                </span>
            {/if}
        {/each}
    </nav>
{/if}
