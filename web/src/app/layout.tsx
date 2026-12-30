import type { Metadata, Viewport } from "next";
import { Bricolage_Grotesque, Geist, Geist_Mono } from "next/font/google";
import { MotionProvider } from "@/components/motion-provider";
import { Avisos } from "@/components/ui";
import "./globals.css";

const geist = Geist({ variable: "--font-geist-sans", subsets: ["latin"] });
const geistMono = Geist_Mono({ variable: "--font-geist-mono", subsets: ["latin"] });
const bricolage = Bricolage_Grotesque({ variable: "--font-bricolage", subsets: ["latin"] });

export const metadata: Metadata = {
  title: { default: "Crédito Certo · cada nota de compra vira crédito", template: "%s · Crédito Certo" },
  description:
    "A CBS começa em 2027. O Crédito Certo lê os XML das notas de compra, calcula o crédito item por item, avisa qual nota vai travar e diz o que pedir ao fornecedor.",
};

export const viewport: Viewport = { themeColor: "#f3efe4", width: "device-width", initialScale: 1, colorScheme: "light" };

export default function RootLayout({ children }: LayoutProps<"/">) {
  return (
    <html lang="pt-BR" className={`${geist.variable} ${geistMono.variable} ${bricolage.variable} h-full antialiased`}>
      <body className="fibra min-h-full">
        <MotionProvider>
          <Avisos>{children}</Avisos>
        </MotionProvider>
      </body>
    </html>
  );
}
