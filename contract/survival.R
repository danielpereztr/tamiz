# Reference for pruebas_ui::supervivencia_r. Run from repository root.
library(survival)
d <- read.csv("ejemplos/supervivencia.csv")
tau <- min(tapply(d$meses, d$grupo, max))
km <- survfit(Surv(meses, evento) ~ grupo, d, conf.type = "log-log")
tab <- summary(km, rmean = tau)$table
s <- summary(km, times = 6)
p <- survdiff(Surv(meses, evento) ~ grupo, d)$pvalue
fit <- summary(coxph(Surv(meses, evento) ~ grupo + edad, d, ties = "efron"))
near <- function(x, y, tol = 1e-8) all(abs(x - y) < tol)
stopifnot(
  near(tab[, "median"], c(9, 21)),
  near(tab[, "rmean"], c(12.21279037, 19.56210290)),
  s$n.risk[1] == 51,
  near(c(s$lower[1], s$upper[1]), c(.5571, .7638), 1e-4),
  near(p, .00230096138131, 1e-10),
  near(fit$coefficients[, "exp(coef)"], c(.486478533795, 1.030172851043)),
  near(fit$coefficients[, "se(coef)"], c(.20987787817, .00767104221582)),
  near(fit$coefficients[, "Pr(>|z|)"], c(.000596399494395, .000106549600205), 1e-9),
  near(fit$concordance["C"], .6307405434204, 1e-10)
)
print(tab)
print(fit$coefficients)
print(fit$concordance)
