<script lang="ts">
    let { message }: { message: string } = $props();
</script>

<p
    class="rounded-xl border border-dashed border-zinc-300 px-4 py-8 text-center text-sm text-zinc-500 dark:border-zinc-700 dark:text-zinc-400"
>
    {message}
</p>
