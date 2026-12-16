# Arguments are private temporary paths, format and a compact column type mask.
args <- commandArgs(trailingOnly = TRUE)
.libPaths(c(file.path(path.expand("~"), ".local/share/tamiz/R"), .libPaths()))
types <- if (args[4] == "-") NA else ifelse(strsplit(args[4], "")[[1]] == "c", "character", "numeric")
d <- read.csv(args[1], check.names = FALSE, colClasses = types, na.strings = "",
              stringsAsFactors = FALSE, fileEncoding = "UTF-8", comment.char = "")
out <- args[2]
format <- args[3]
if (format %in% c("dta","sav")) {
    original <- names(d)
    safe <- gsub("[^A-Za-z0-9_]", "_", original)
    safe <- ifelse(grepl("^[A-Za-z]", safe), safe, paste0("v_", safe))
    safe <- substr(safe, 1, 25)
    duplicate <- duplicated(tolower(safe))
    if (any(duplicate)) safe <- paste0(safe, "_", seq_along(safe))
    names(d) <- safe
    for (i in seq_along(d)) attr(d[[i]],"label") <- substr(original[i],1,80)
}
switch(format,
       xlsx = {stopifnot(nrow(d)<1048576,ncol(d)<=16384);writexl::write_xlsx(d,out)},
       sav = haven::write_sav(d,out),
       dta = haven::write_dta(d,out,version=14),
       rds = saveRDS(d,out),
       stop("Invalid format"))
