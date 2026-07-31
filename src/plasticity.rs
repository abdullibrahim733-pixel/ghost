use crate::ir::*;

#[derive(Debug, Clone)]
pub enum PlasticOp {
    Reward {
        target: String,
        activation: String,
        amount: f64,
    },
    Punish {
        target: String,
        activation: String,
        amount: f64,
    },
    Mutate {
        target: String,
        threshold: f64,
    },
}

pub struct PlasticityLowering;

impl PlasticityLowering {
    pub fn new() -> Self {
        PlasticityLowering
    }

    /// Lower a plasticity statement into IR statements.
    /// Reward: weight += learning_rate * amount * activation
    /// Punish: weight -= learning_rate * amount * activation
    /// Mutate: if |weight| < threshold, reinitialize with random value
    pub fn lower_reward(
        &self,
        target: &IrExpr,
        activation: &IrExpr,
        amount: &IrExpr,
    ) -> Vec<IrStmt> {
        let target_name = self.expr_name(target);
        let lr = IrExpr::ConstFloat(0.001, IrType::F32);
        let delta = IrExpr::Binary(
            IrBinOp::Mul,
            Box::new(IrExpr::Binary(
                IrBinOp::Mul,
                Box::new(amount.clone()),
                Box::new(IrExpr::Cast(Box::new(activation.clone()), IrType::F32)),
                IrType::F32,
            )),
            Box::new(lr),
            IrType::F32,
        );

        vec![IrStmt::Assign(
            IrExpr::Var(target_name.clone(), IrType::F32),
            IrExpr::Binary(
                IrBinOp::Add,
                Box::new(IrExpr::Load(Box::new(IrExpr::Var(
                    target_name,
                    IrType::F32,
                )))),
                Box::new(delta),
                IrType::F32,
            ),
        )]
    }

    pub fn lower_punish(
        &self,
        target: &IrExpr,
        activation: &IrExpr,
        amount: &IrExpr,
    ) -> Vec<IrStmt> {
        let target_name = self.expr_name(target);
        let lr = IrExpr::ConstFloat(0.001, IrType::F32);
        let delta = IrExpr::Binary(
            IrBinOp::Mul,
            Box::new(IrExpr::Binary(
                IrBinOp::Mul,
                Box::new(amount.clone()),
                Box::new(IrExpr::Cast(Box::new(activation.clone()), IrType::F32)),
                IrType::F32,
            )),
            Box::new(lr),
            IrType::F32,
        );

        vec![IrStmt::Assign(
            IrExpr::Var(target_name.clone(), IrType::F32),
            IrExpr::Binary(
                IrBinOp::Sub,
                Box::new(IrExpr::Load(Box::new(IrExpr::Var(
                    target_name,
                    IrType::F32,
                )))),
                Box::new(delta),
                IrType::F32,
            ),
        )]
    }

    pub fn lower_mutate(&self, target: &IrExpr, threshold: &IrExpr) -> Vec<IrStmt> {
        let target_name = self.expr_name(target);
        let val = IrExpr::Load(Box::new(IrExpr::Var(target_name.clone(), IrType::F32)));
        let abs_val = IrExpr::Unary(IrUnOp::Neg, Box::new(val.clone()), IrType::F32);
        let cond = IrExpr::Binary(
            IrBinOp::Lt,
            Box::new(abs_val),
            Box::new(threshold.clone()),
            IrType::Bool,
        );

        vec![IrStmt::If(
            cond,
            vec![IrStmt::Assign(
                IrExpr::Var(target_name, IrType::F32),
                IrExpr::ConstFloat(0.0, IrType::F32),
            )],
            Vec::new(),
        )]
    }

    fn expr_name(&self, expr: &IrExpr) -> String {
        match expr {
            IrExpr::Var(name, _) => name.clone(),
            IrExpr::Field(recv, name, _) => format!("{}.{}", self.expr_name(recv), name),
            _ => format!("{:?}", expr),
        }
    }
}
