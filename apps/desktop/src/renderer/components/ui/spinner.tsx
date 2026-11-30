export function Spinner({ label }: { readonly label: string }) {
  return (
    <span
      role="status"
      aria-label={label}
      className="inline-block size-3.5 animate-spin rounded-full border-[1.5px] border-muted-foreground/60 border-t-transparent [animation-duration:600ms]"
    />
  );
}
