# Rscript --vanilla contract/hypotheses.R > contract/hypotheses.tsv
options(digits=16, warn=-1)
d <- read.csv("ejemplos/contrastes.csv")
x <- d$antes
y <- d$despues
g <- d$grupo
a <- d$exito
b <- d$control
n <- length(x)
for (alt in c("two.sided","less","greater")) {
  put <- function(name,p) cat(paste(name,alt,sprintf("%.16g",p),sep="\t"),"\n",sep="")
  put("one_t", t.test(x,mu=5,alternative=alt)$p.value)
  put("paired_t", t.test(x,y,paired=TRUE,alternative=alt)$p.value)
  put("welch", t.test(x~g,alternative=alt)$p.value)
  put("student", t.test(x~g,var.equal=TRUE,alternative=alt)$p.value)
  put("binomial", binom.test(sum(a),n,p=.4,alternative=alt)$p.value)
  put("proportions", prop.test(tapply(a,g,sum),table(g),correct=FALSE,alternative=alt)$p.value)
  put("fisher",fisher.test(table(a,g),alternative=alt)$p.value)
  put("pearson",cor.test(x,y,alternative=alt)$p.value)
  put("spearman",cor.test(x,y,method="spearman",exact=FALSE,alternative=alt)$p.value)
  put("mann_whitney",wilcox.test(x~g,exact=FALSE,correct=FALSE,alternative=alt)$p.value)
  put("wilcoxon",wilcox.test(x,y,paired=TRUE,exact=FALSE,correct=FALSE,alternative=alt)$p.value)
  z <- (n-1)*var(x)/5
  l <- pchisq(z,n-1)
  put("variance",switch(alt,two.sided=2*min(l,1-l),less=l,greater=1-l))
  put("variance_ratio",var.test(x~g,alternative=alt)$p.value)
  if (alt=="two.sided"){
    put("anova",oneway.test(x~g,var.equal=TRUE)$p.value)
    put("kruskal_wallis",kruskal.test(x~g)$p.value)
    put("chi_square",chisq.test(table(a,g),correct=FALSE)$p.value)
    put("mc_nemar",mcnemar.test(table(a,b),correct=FALSE)$p.value)
  }
}
