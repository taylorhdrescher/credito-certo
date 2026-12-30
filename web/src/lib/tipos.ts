/**
 * O formato do JSON que a API devolve. Dinheiro e percentual chegam como
 * texto decimal ("1234.56", "10.4"): o navegador nunca faz conta de dinheiro
 * com float, só mostra.
 */

export type Dinheiro = string;
export type Percentual = string;

export type Papel = "dono" | "compras" | "contador";
export type Regime = "simples_nacional" | "simples_excesso_sublimite" | "normal" | "mei";
export type EstadoCaso = "aberta" | "cobrada" | "resolvida" | "descartada";
export type SituacaoNota = "ok" | "travada" | "sem_direito" | "substituida";
export type Categoria = "insumo" | "revenda" | "uso_pessoal";
export type Gravidade = "trava" | "alerta";

export interface Eu {
  nome: string;
  email: string;
  papel: Papel;
  empresa: { nome: string; cnpj: string };
  hoje: string;
  demo: boolean;
}

export interface Totais {
  compras: Dinheiro;
  apropriavel: Dinheiro;
  travado: Dinheiro;
  perdido: Dinheiro;
  sem_direito: Dinheiro;
  notas: number;
  notas_travadas: number;
  taxa_credito: Percentual;
}

export interface Painel {
  mes: string;
  meses: string[];
  totais: Totais;
  serie: (Totais & { mes: string })[];
  pendencias: {
    abertas: number;
    cobradas: number;
    atrasadas: number;
    resolvidas: number;
    descartadas: number;
    em_risco: Dinheiro;
    recuperado: Dinheiro;
    perdido: Dinheiro;
  };
  fila: {
    caso_id: string;
    nota_id: string;
    fornecedor: string;
    numero: number;
    em_risco: Dinheiro;
    estado: EstadoCaso;
    atrasado: boolean;
    dias_aberto: number;
    problema: string;
  }[];
  destaque: {
    descricao: string;
    unidade: string;
    etiqueta: string;
    de_verdade: string;
    diferenca_unitaria: string;
    economia_possivel: Dinheiro;
  } | null;
  economia_total: Dinheiro;
  fornecedores_problema: { nome: string; travado: Dinheiro; notas_com_trava: number; notas: number }[];
}

export interface FornecedorNota {
  nome: string;
  cnpj: string;
  raiz: string;
  regime: string;
}

export interface NotaResumo {
  id: string;
  chave: string;
  numero: number;
  serie: number;
  emitida_em: string;
  competencia: string;
  fornecedor: FornecedorNota;
  valor_nota: Dinheiro;
  apropriavel: Dinheiro;
  travado: Dinheiro;
  sem_direito: Dinheiro;
  travas: number;
  alertas: number;
  situacao: SituacaoNota;
  caso: EstadoCaso | null;
}

export interface Parcela {
  aliquota: Percentual;
  reducao: Percentual | null;
  valor: Dinheiro;
}

export interface Item {
  numero: number;
  codigo: string;
  descricao: string;
  ncm: string;
  cfop: string;
  unidade: string;
  quantidade: string;
  valor_unitario: string;
  valor_produto: Dinheiro;
  desconto: Dinheiro;
  frete: Dinheiro;
  outros: Dinheiro;
  tributos: {
    cst: string;
    class_trib: string;
    base: Dinheiro;
    cbs: Parcela | null;
    ibs_uf: Parcela | null;
    ibs_mun: Parcela | null;
  } | null;
}

export interface Participante {
  cnpj: string;
  nome: string;
  uf: string;
}

export interface NotaFiscal {
  chave: string;
  modelo: string;
  serie: number;
  numero: number;
  emitida_em: string;
  emitente: Participante;
  regime: Regime;
  destinatario: Participante;
  itens: Item[];
  totais: {
    valor_produtos: Dinheiro;
    valor_nota: Dinheiro;
    ibs_cbs: { base: Dinheiro; ibs: Dinheiro; cbs: Dinheiro } | null;
  };
  referencias: string[];
  protocolo: { status: number; motivo: string; numero: string } | null;
}

export type SituacaoItem =
  | { tipo: "apropriavel" }
  | { tipo: "travado" }
  | { tipo: "sem_direito"; motivo: "antes_da_vigencia" | "uso_pessoal" | "sem_tributo" | "substituida" };

export interface CreditoItem {
  item: number;
  categoria: Categoria;
  valor_operacao: Dinheiro;
  cbs: Dinheiro;
  ibs: Dinheiro;
  total: Dinheiro;
  estimado: boolean;
  situacao: SituacaoItem;
}

export interface Achado {
  codigo: string;
  gravidade: Gravidade;
  item: number | null;
  titulo: string;
  explicacao: string;
  pedido: string;
  detalhe: string;
}

export interface Evento {
  em: string;
  tipo: string;
  detalhe: string;
  quem: string | null;
}

export interface NotaDetalhe extends NotaResumo {
  arquivo: string;
  importada_em: string;
  nota: NotaFiscal;
  credito: { itens: CreditoItem[]; apropriavel: Dinheiro; travado: Dinheiro; sem_direito: Dinheiro };
  achados: Achado[];
  caso_id: string | null;
  substituida_por: { id: string; numero: number } | null;
  substitui: { id: string; numero: number }[];
  pode_marcar: boolean;
  eventos: Evento[];
}

export interface ResultadoArquivo {
  arquivo: string;
  situacao: "importada" | "duplicada" | "recusada";
  mensagem: string;
  nota_id: string | null;
  fornecedor: string | null;
  numero: number | null;
  apropriavel: Dinheiro;
  travado: Dinheiro;
  travas: number;
  resolveu: string | null;
  aviso: string | null;
}

export interface CasoResumo {
  id: string;
  nota_id: string;
  estado: EstadoCaso;
  atrasado: boolean;
  dias_aberto: number;
  cobrancas: number;
  aberto_em: string;
  ultima_cobranca: string | null;
  encerrado_em: string | null;
  motivo_descarte: string | null;
  em_risco: Dinheiro;
  recuperado: Dinheiro;
  fornecedor: { nome: string; cnpj: string; regime: string };
  numero: number;
  emitida_em: string;
  problemas: string[];
  substituta_id: string | null;
}

export interface CasoDetalhe extends CasoResumo {
  chave: string;
  achados: Achado[];
  carta: string;
  eventos: Evento[];
  pode_cobrar: boolean;
  pode_descartar: boolean;
}

export interface ResumoFornecedor {
  raiz: string;
  cnpj: string;
  nome: string;
  regime: Regime;
  notas: number;
  notas_com_trava: number;
  compras: Dinheiro;
  apropriavel: Dinheiro;
  travado: Dinheiro;
  taxa_credito: Percentual;
  taxa_problema: Percentual;
  ultima_compra: string;
}

export interface Oferta {
  fornecedor_raiz: string;
  fornecedor_nome: string;
  regime: Regime;
  quantidade: string;
  valor: Dinheiro;
  credito: Dinheiro;
  credito_potencial: Dinheiro;
  preco_unitario: string;
  credito_unitario: string;
  custo_efetivo: string;
  custo_se_corrigir: string;
}

export interface Insumo {
  ncm: string;
  unidade: string;
  descricao: string;
  ofertas: Oferta[];
  mais_barato_na_etiqueta: string;
  inverte: boolean;
  economia_possivel: Dinheiro;
}

export interface Comparador {
  insumos: Insumo[];
  economia_total: Dinheiro;
  invertidos: number;
}

export interface Cenario {
  credito_a_cada_100: Dinheiro;
  credito_dos_clientes: Dinheiro;
  tributos_do_mes: Dinheiro;
}

export interface Simulacao {
  simples: Cenario;
  hibrido: Cenario;
  custo_extra: Dinheiro;
  ganho_dos_clientes: Dinheiro;
  saldo: Dinheiro;
  desconto_possivel: Percentual;
  recomendacao: "ficar_no_simples" | "empate" | "hibrido_pode_compensar";
  aliquota_cheia: Percentual;
}

export interface Vigencia {
  inicio: string;
  fim: string | null;
  cbs: Percentual;
  ibs_uf: Percentual;
  ibs_mun: Percentual;
  gera_credito: boolean;
  descricao: string;
  fonte: string;
}

export interface Regras {
  vigencias: Vigencia[];
  codigos: {
    codigo: string;
    gravidade: Gravidade;
    nota_inteira: boolean;
    titulo: string;
    explicacao: string;
    pedido: string;
  }[];
}

export interface Exemplo {
  nome: string;
  descricao: string;
}
