/** 占位页元信息：路径 -> 标题与描述 */
export interface PageMeta {
  title: string;
  desc: string;
}

export const pageMeta: Record<string, PageMeta> = {
  '/website/ssl': { title: 'SSL 证书', desc: '申请、上传与续签 SSL 证书' },
  '/website/runtime': { title: '运行环境', desc: '管理 PHP、Node.js、Go、Python、Java 等运行环境' },
};
