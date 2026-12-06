import mark from "../../assets/bolai-mark.png";

/** The compact BOL AI mark, used where Handy's hand icon used to be. */
const BolAIMark = ({
  width,
  height,
  className,
}: {
  width?: number | string;
  height?: number | string;
  className?: string;
}) => (
  <img
    src={mark}
    width={width || 24}
    height={height || 24}
    className={className}
    alt=""
    aria-hidden="true"
    draggable={false}
  />
);

export default BolAIMark;
