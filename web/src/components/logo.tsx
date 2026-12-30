/** O símbolo: uma nota com o canto dobrado e o visto de "crédito certo". */
export function Logo({ className = "h-7 w-7" }: { className?: string }) {
  return (
    <svg viewBox="0 0 32 32" className={className} aria-hidden="true">
      <path d="M7 3h13l6 6v20H7z" fill="var(--color-cartao)" stroke="var(--color-tinta)" strokeWidth="2" strokeLinejoin="round" />
      <path d="M20 3v6h6" fill="none" stroke="var(--color-tinta)" strokeWidth="2" strokeLinejoin="round" />
      <path d="M11 12h6M11 16h10" stroke="var(--color-tinta-3)" strokeWidth="1.6" strokeLinecap="round" />
      <path d="m11.5 21.5 3 3 6.5-7" fill="none" stroke="var(--color-credito)" strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function Marca({ className = "" }: { className?: string }) {
  return (
    <span className={`inline-flex items-center gap-2 font-display text-lg font-semibold tracking-tight ${className}`}>
      <Logo />
      Crédito Certo
    </span>
  );
}
