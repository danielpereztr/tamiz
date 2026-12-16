x <- read.csv("contract/scores.csv", na.strings="")$aciertos
p <- x * 2
keep <- p >= 4
v <- p[which(keep)]
stopifnot(length(x)==5, sum(is.na(p))==1, sum(!keep,na.rm=TRUE)==1,
          identical(as.numeric(v),c(4,6,8)), sum(v)==18, mean(v)==6,
          mean(p,na.rm=TRUE)==5, mean(p[which(p>=6)])==7,
          length(which(p>=10))==0)
cat("Referencia independiente correcta. Media filtrada 6, sin filtro 5, umbral 6 da 7. Umbral 10 sin casos.\n")
